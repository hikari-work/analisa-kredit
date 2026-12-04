//! PENJAMIN directory: debitur CIFs that carry the PENJAMIN role.

use super::*;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    pub(super) q: Option<String>,
    pub(super) limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct SearchItem {
    pub(super) id: String,
    pub(super) text: String,
    pub(super) detail: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct SearchRow {
    pub(super) cif: String,
    pub(super) nama_sesuai_id: String,
    pub(super) alamat: Option<String>,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) desa: Option<String>,
    pub(super) kecamatan: Option<String>,
    pub(super) kabupaten: Option<String>,
    pub(super) provinsi: Option<String>,
}

impl SearchRow {
    pub(super) fn detail(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut push = |v: Option<&str>, prefix: &str| {
            if let Some(v) = v
                && !v.trim().is_empty()
            {
                parts.push(format!("{prefix}{v}"));
            }
        };
        push(self.alamat.as_deref(), "");
        push(Some(&self.rt), "RT. ");
        push(Some(&self.rw), "RW. ");
        push(self.desa.as_deref(), "Ds. ");
        push(self.kecamatan.as_deref(), "Kec. ");
        push(self.kabupaten.as_deref(), "Kab. ");
        push(self.provinsi.as_deref(), "Prop. ");
        parts.join(" ")
    }
}

pub(super) async fn list_guarantors(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<List<SearchItem>>> {
    user.require_role_exact(&READ_ROLES)?;
    let limit = LimitParams { limit: q.limit }.resolve(50)?;
    let page = Page {
        page: 1,
        per_page: limit,
        offset: 0,
    };

    let query = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let Some(query) = query else {
        return Ok(Json(List::new(Vec::new(), 0, &page)));
    };

    const WHERE: &str = "WHERE (d.cif LIKE $1 || '%'
        OR lower(f_unaccent(d.nama_sesuai_id)) LIKE '%' || lower(f_unaccent($1)) || '%')";

    let rows = sqlx::query_as::<_, SearchRow>(&format!(
        "SELECT DISTINCT d.cif, d.nama_sesuai_id, d.alamat, d.rt, d.rw,
                desa.nama AS desa, kec.nama AS kecamatan, kab.nama AS kabupaten,
                prov.nama AS provinsi
           FROM debitur d
           JOIN permohonan_penjamin p ON p.cif_penjamin = d.cif
           JOIN permohonan_kredit k ON k.id_kredit = p.id_kredit AND k.deleted_at IS NULL
           LEFT JOIN ref_desa desa ON desa.kode = d.kode_desa
           LEFT JOIN ref_kecamatan kec ON kec.kode = d.kode_kecamatan
           LEFT JOIN ref_kabupaten kab ON kab.kode = d.kode_kabupaten
           LEFT JOIN ref_provinsi prov ON prov.kode = d.kode_provinsi
           {WHERE}
          ORDER BY d.nama_sesuai_id, d.cif
          LIMIT $2"
    ))
    .bind(&query)
    .bind(limit)
    .fetch_all(&st.pool)
    .await?;

    let total: i64 = sqlx::query_scalar(&format!(
        "SELECT count(DISTINCT d.cif)
           FROM debitur d
           JOIN permohonan_penjamin p ON p.cif_penjamin = d.cif
           JOIN permohonan_kredit k ON k.id_kredit = p.id_kredit AND k.deleted_at IS NULL
           {WHERE}"
    ))
    .bind(&query)
    .fetch_one(&st.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| SearchItem {
            text: format!("{} - {}", r.cif, r.nama_sesuai_id.to_uppercase()),
            detail: r.detail(),
            id: r.cif,
        })
        .collect();
    Ok(Json(List::new(items, total, &page)))
}
