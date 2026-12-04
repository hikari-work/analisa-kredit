//! DEB-1.

use super::*;

#[derive(Deserialize)]
pub(super) struct ListQuery {
    pub(super) q: Option<String>,
    pub(super) page: Option<i64>,
    pub(super) per_page: Option<i64>,
    pub(super) format: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct DetailRow {
    pub(super) cif: String,
    pub(super) nama: String,
    pub(super) alamat: Option<String>,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) desa: Option<String>,
    pub(super) kecamatan: Option<String>,
    pub(super) kabupaten: Option<String>,
    pub(super) provinsi: Option<String>,
}

impl DetailRow {
    pub(super) fn detail(&self) -> String {
        format!(
            "{} RT. {} RW. {} Ds. {} Kec. {} Kab. {} Prop. {}",
            self.alamat.as_deref().unwrap_or(""),
            self.rt,
            self.rw,
            self.desa.as_deref().unwrap_or(""),
            self.kecamatan.as_deref().unwrap_or(""),
            self.kabupaten.as_deref().unwrap_or(""),
            self.provinsi.as_deref().unwrap_or(""),
        )
    }
}

#[derive(Serialize)]
pub(super) struct DebtorListItem {
    pub(super) cif: String,
    pub(super) nama: String,
    pub(super) detail: String,
}

#[derive(Serialize)]
pub(super) struct Select2Item {
    pub(super) id: String,
    pub(super) text: String,
    pub(super) detail: String,
}

pub(super) async fn list_debtors(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Response> {
    let page = PageParams {
        page: q.page,
        per_page: q.per_page,
    }
    .resolve()?;
    let select2 = q.format.as_deref() == Some("select2");

    let query = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let Some(query) = query.filter(|s| s.chars().count() >= 2) else {
        return if select2 {
            Ok(Json(Vec::<Select2Item>::new()).into_response())
        } else {
            Ok(Json(List::new(Vec::<DebtorListItem>::new(), 0, &page)).into_response())
        };
    };

    let rows = sqlx::query_as::<_, DetailRow>(
        "SELECT d.cif, d.nama_sesuai_id AS nama, d.alamat, d.rt, d.rw,
                desa.nama AS desa, kec.nama AS kecamatan, kab.nama AS kabupaten,
                prov.nama AS provinsi
           FROM debitur d
           LEFT JOIN ref_desa desa ON desa.kode = d.kode_desa
           LEFT JOIN ref_kecamatan kec ON kec.kode = d.kode_kecamatan
           LEFT JOIN ref_kabupaten kab ON kab.kode = d.kode_kabupaten
           LEFT JOIN ref_provinsi prov ON prov.kode = d.kode_provinsi
          WHERE lower(f_unaccent(d.nama_sesuai_id)) LIKE '%' || lower(f_unaccent($1)) || '%'
             OR lower(f_unaccent(coalesce(d.nama_lengkap,''))) LIKE '%' || lower(f_unaccent($1)) || '%'
             OR d.cif LIKE $1 || '%'
          ORDER BY d.nama_sesuai_id, d.cif
          LIMIT $2 OFFSET $3",
    )
    .bind(&query)
    .bind(page.per_page)
    .bind(page.offset)
    .fetch_all(&st.pool)
    .await?;

    if select2 {
        let items: Vec<Select2Item> = rows
            .iter()
            .map(|r| Select2Item {
                id: r.cif.clone(),
                text: format!("{} - {}", r.cif, r.nama),
                detail: r.detail(),
            })
            .collect();
        return Ok(Json(items).into_response());
    }

    let total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM debitur d
          WHERE lower(f_unaccent(d.nama_sesuai_id)) LIKE '%' || lower(f_unaccent($1)) || '%'
             OR lower(f_unaccent(coalesce(d.nama_lengkap,''))) LIKE '%' || lower(f_unaccent($1)) || '%'
             OR d.cif LIKE $1 || '%'",
    )
    .bind(&query)
    .fetch_one(&st.pool)
    .await?;

    let items: Vec<DebtorListItem> = rows
        .into_iter()
        .map(|r| {
            let detail = r.detail();
            DebtorListItem {
                cif: r.cif,
                nama: r.nama,
                detail,
            }
        })
        .collect();
    Ok(Json(List::new(items, total, &page)).into_response())
}
