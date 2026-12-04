//! LCM-1 list.

use super::*;

#[derive(Debug, Deserialize)]
pub(super) struct ListQuery {
    pub(super) page: Option<i64>,
    pub(super) per_page: Option<i64>,
    pub(super) kriteria: Option<i16>,
    pub(super) kantor: Option<String>,
    pub(super) q: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct ListRow {
    pub(super) id_kredit: String,
    pub(super) id_debitur: String,
    pub(super) debitur: String,
    pub(super) alamat: Option<String>,
    pub(super) kode_kantor: String,
    pub(super) tipe: String,
    pub(super) tanggal_ajuan: NaiveDate,
    pub(super) nominal_ajuan: Decimal,
    pub(super) plafon: Decimal,
    pub(super) jangka_waktu: i16,
    pub(super) suku_bunga: Decimal,
    pub(super) sistem_angsuran: String,
    pub(super) tanggal_rl: Option<NaiveDate>,
    pub(super) tanggal_jt: Option<NaiveDate>,
    pub(super) kewenangan: i16,
    pub(super) status: String,
    pub(super) bisnis: i32,
    pub(super) analis: i32,
    pub(super) risiko: i32,
    pub(super) legal: i32,
    pub(super) pemutus: i32,
}

pub(super) const LIST_FROM: &str = "FROM komite_putusan kp
       JOIN permohonan_kredit pk USING (id_kredit)
       JOIN debitur d ON d.cif = pk.cif
       LEFT JOIN ref_opsi t ON t.domain = 'tipe_kredit' AND t.kode = pk.tipe_kredit::text
       LEFT JOIN v_komite_status_catatan sc USING (id_kredit)";

pub(super) const LIST_WHERE: &str = "WHERE pk.deleted_at IS NULL
         AND ($1::smallint IS NULL OR kp.kewenangan = $1)
         AND ($2::text IS NULL OR pk.kode_kantor = $2)
         AND ($3::text IS NULL
              OR lower(f_unaccent(COALESCE(d.nama_lengkap, d.nama_sesuai_id)))
                 LIKE '%' || lower(f_unaccent($3)) || '%'
              OR pk.id_kredit LIKE '%' || $3 || '%'
              OR pk.cif LIKE '%' || $3 || '%')
         AND ($4 OR pk.kode_kantor = $5)";

pub(super) const LIST_COLS: &str = "SELECT pk.id_kredit,
       pk.cif AS id_debitur,
       COALESCE(d.nama_lengkap, d.nama_sesuai_id) AS debitur,
       d.alamat,
       pk.kode_kantor,
       COALESCE(t.nama, pk.tipe_kredit::text) AS tipe,
       pk.tanggal_ajuan,
       pk.nominal_ajuan,
       pk.plafon,
       pk.jangka_waktu,
       pk.suku_bunga,
       pk.sistem_angsuran,
       pk.realisasi AS tanggal_rl,
       pk.jatuh_tempo AS tanggal_jt,
       kp.kewenangan,
       kp.status,
       COALESCE(sc.bisnis, 0) AS bisnis,
       COALESCE(sc.analis, 0) AS analis,
       COALESCE(sc.risiko, 0) AS risiko,
       COALESCE(sc.legal, 0) AS legal,
       COALESCE(sc.pemutus, 0) AS pemutus";

#[derive(sqlx::FromRow)]
pub(super) struct SummaryRow {
    pub(super) kewenangan: i16,
    pub(super) jumlah: i64,
    pub(super) total_plafon: Decimal,
}

pub(super) async fn list_committee(
    State(st): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Value>> {
    if let Some(k) = q.kriteria
        && !matches!(k, 10 | 20 | 40 | 50)
    {
        return Err(ApiError::validation("kriteria harus 10, 20, 40, atau 50.")
            .field("kriteria", "harus 10/20/40/50"));
    }

    let page = PageParams {
        page: q.page,
        per_page: q.per_page,
    }
    .resolve()?;
    let office = q
        .kantor
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let qtext = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let all_offices = sees_all(&user);

    let sql = format!(
        "{LIST_COLS}\n{LIST_FROM}\n{LIST_WHERE}\nORDER BY pk.tanggal_ajuan DESC, pk.id_kredit DESC\nLIMIT $6 OFFSET $7"
    );
    let rows = sqlx::query_as::<_, ListRow>(&sql)
        .bind(q.kriteria)
        .bind(office.as_deref())
        .bind(qtext.as_deref())
        .bind(all_offices)
        .bind(&user.kode_kantor)
        .bind(page.per_page)
        .bind(page.offset)
        .fetch_all(&st.pool)
        .await?;

    let count_sql = format!("SELECT count(*) {LIST_FROM}\n{LIST_WHERE}");
    let total: i64 = sqlx::query_scalar(&count_sql)
        .bind(q.kriteria)
        .bind(office.as_deref())
        .bind(qtext.as_deref())
        .bind(all_offices)
        .bind(&user.kode_kantor)
        .fetch_one(&st.pool)
        .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let action = if matches!(r.status.as_str(), "SUBMITTED" | "IN_REVIEW") {
                "PROSES_LC"
            } else {
                "ARSIP"
            };
            json!({
                "id_kredit": r.id_kredit,
                "id_debitur": r.id_debitur,
                "debitur": r.debitur,
                "alamat": r.alamat,
                "kode_kantor": r.kode_kantor,
                "tipe": r.tipe,
                "tanggal_ajuan": r.tanggal_ajuan,
                "nominal_ajuan": f64v(r.nominal_ajuan),
                "plafon": f64v(r.plafon),
                "jangka_waktu": r.jangka_waktu,
                "suku_bunga": f64v(r.suku_bunga),
                "sistem_angsuran": r.sistem_angsuran,
                "tanggal_rl": r.tanggal_rl,
                "tanggal_jt": r.tanggal_jt,
                "kewenangan": r.kewenangan,
                "status": r.status,
                "status_catatan": {
                    "bisnis": r.bisnis,
                    "analis": r.analis,
                    "risiko": r.risiko,
                    "legal": r.legal,
                    "pemutus": r.pemutus,
                },
                "aksi": action,
            })
        })
        .collect();

    let sums = sqlx::query_as::<_, SummaryRow>(
        "SELECT kp.kewenangan,
                count(*) AS jumlah,
                COALESCE(sum(pk.plafon), 0) AS total_plafon
           FROM komite_putusan kp
           JOIN permohonan_kredit pk USING (id_kredit)
          GROUP BY kp.kewenangan
          ORDER BY kp.kewenangan",
    )
    .fetch_all(&st.pool)
    .await?;

    let summary: Vec<Value> = [10i16, 20, 40, 50]
        .iter()
        .map(|k| {
            let row = sums.iter().find(|r| r.kewenangan == *k);
            json!({
                "kewenangan": k,
                "jumlah": row.map(|r| r.jumlah).unwrap_or(0),
                "total_plafon": f64v(row.map(|r| r.total_plafon).unwrap_or(Decimal::ZERO)),
            })
        })
        .collect();

    Ok(Json(json!({
        "items": items,
        "total": total,
        "page": page.page,
        "per_page": page.per_page,
        "ringkasan": summary,
    })))
}
