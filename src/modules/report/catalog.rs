//! Report catalog types, page-break parsing, and the LAP-1 catalog handler.

use super::*;

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct PageBreak {
    pub(super) field: String,
    pub(super) label: String,
    pub(super) kind: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct ReportDbRow {
    pub(super) kode: i16,
    pub(super) jenis: i16,
    pub(super) nama: String,
    pub(super) template_key: Option<String>,
    pub(super) page_breaks: SqlJson<Vec<PageBreak>>,
}

#[derive(Serialize)]
pub(super) struct Catalog {
    pub(super) jenis: Vec<CatalogKind>,
}

#[derive(Serialize)]
pub(super) struct CatalogKind {
    pub(super) jenis: &'static str,
    pub(super) legacy_id: i16,
    pub(super) nama: &'static str,
    pub(super) laporan: Vec<CatalogItem>,
}

#[derive(Serialize)]
pub(super) struct CatalogItem {
    pub(super) kode: i16,
    pub(super) nama: String,
    pub(super) template_key: Option<String>,
    pub(super) page_breaks: Vec<PageBreak>,
}

pub(super) fn kind_meta(kind: i16) -> Option<(&'static str, &'static str)> {
    match kind {
        1 => Some(("ANALISA", "Analisa")),
        2 => Some(("LEGALITAS", "Legalitas")),
        9 => Some(("UJICOBA", "Ujicoba")),
        _ => None,
    }
}

pub(super) fn normalize_kind(input: &str) -> Option<i16> {
    match input.trim().to_ascii_uppercase().as_str() {
        "1" | "ANALISA" => Some(1),
        "2" | "LEGALITAS" => Some(2),
        "9" | "UJICOBA" => Some(9),
        _ => None,
    }
}

pub(super) fn value_kind(v: &Value) -> Option<i16> {
    match v {
        Value::String(s) => normalize_kind(s),
        Value::Number(n) => n
            .as_i64()
            .and_then(|x| i16::try_from(x).ok())
            .filter(|x| matches!(x, 1 | 2 | 9)),
        _ => None,
    }
}

pub(super) fn value_code(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub(super) fn resolve_page_breaks(
    input: &[String],
    allowed: &[PageBreak],
) -> ApiResult<Vec<String>> {
    let allowed: Vec<&str> = allowed.iter().map(|p| p.field.as_str()).collect();
    let mut out: Vec<String> = Vec::new();
    for raw in input {
        let field = raw.trim();
        if !allowed.contains(&field) {
            return Err(ApiError::unprocessable(format!(
                "page_break {field} tidak ada pada laporan ini."
            ))
            .field("page_breaks", format!("{field} tidak dikenal")));
        }
        if !out.iter().any(|f| f == field) {
            out.push(field.to_string());
        }
    }
    if out.len() > 29 {
        return Err(
            ApiError::unprocessable("Maksimal 29 page_break.").field("page_breaks", "maksimal 29")
        );
    }
    Ok(out)
}

pub(super) fn selected_from_query(q: &HashMap<String, String>) -> Vec<String> {
    let mut picked: Vec<(u32, String)> = q
        .iter()
        .filter(|(k, v)| v.eq_ignore_ascii_case("y") && k.starts_with("pb"))
        .filter_map(|(k, _)| {
            let n: u32 = k[2..].parse().ok()?;
            (1..=99).contains(&n).then(|| (n, k.clone()))
        })
        .collect();
    picked.sort_by_key(|(n, _)| *n);
    picked.into_iter().map(|(_, k)| k).collect()
}

pub(super) fn sanitize_filename(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if cleaned.is_empty() {
        "laporan.pdf".to_string()
    } else {
        cleaned
    }
}

pub(super) fn required_nik(value: Option<String>, field: &str, digits: usize) -> ApiResult<String> {
    let s = value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::not_found("Debitur tidak ditemukan."))?;
    if s.chars().count() != digits || !s.chars().all(|c| c.is_ascii_digit()) {
        return Err(
            ApiError::validation(format!("{field} harus {digits} digit."))
                .field(field, format!("harus {digits} digit")),
        );
    }
    Ok(s)
}

pub(super) fn required_credit(value: Option<String>) -> ApiResult<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::not_found("Kredit tidak ditemukan."))
}

pub(super) async fn catalog(
    State(st): State<AppState>,
    _user: AuthUser,
) -> ApiResult<Json<Catalog>> {
    let rows = sqlx::query_as::<_, ReportDbRow>(
        "SELECT kode::smallint AS kode, jenis, nama, template_key, page_breaks
           FROM ref_laporan WHERE aktif ORDER BY jenis, urut",
    )
    .fetch_all(&st.pool)
    .await?;

    let mut groups: Vec<CatalogKind> = Vec::new();
    for r in rows {
        let Some((kind, label)) = kind_meta(r.jenis) else {
            continue;
        };
        if groups.last().map(|g| g.legacy_id) != Some(r.jenis) {
            groups.push(CatalogKind {
                jenis: kind,
                legacy_id: r.jenis,
                nama: label,
                laporan: Vec::new(),
            });
        }
        if let Some(g) = groups.last_mut() {
            g.laporan.push(CatalogItem {
                kode: r.kode,
                nama: r.nama,
                template_key: r.template_key,
                page_breaks: r.page_breaks.0,
            });
        }
    }
    Ok(Json(Catalog { jenis: groups }))
}
