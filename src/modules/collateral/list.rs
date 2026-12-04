//! AGN-3 / AGN-11: list agunan and the kredit ringkasan.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct TotalsRow {
    pub(super) total: i64,
    pub(super) total_nilai_pasar: Decimal,
    pub(super) total_nilai_bank: Decimal,
    pub(super) total_nilai_diagunkan: Decimal,
}

#[derive(Serialize)]
pub(super) struct Totals {
    pub(super) total: i64,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_nilai_pasar: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_nilai_bank: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_nilai_diagunkan: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) plafon: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) ltv: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) ltv_max: Decimal,
    pub(super) deviasi_ltv: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct ListRow {
    pub(super) id_agunan: String,
    pub(super) legacy_id_agunan: Option<String>,
    pub(super) kode_jenis: String,
    pub(super) nama_jenis: String,
    pub(super) kelompok: String,
    pub(super) nilai_pasar: Decimal,
    pub(super) nilai_bank: Decimal,
    pub(super) nilai_appraisal_pasar: Decimal,
    pub(super) nilai_appraisal_likuidasi: Decimal,
    pub(super) nilai_diagunkan: Decimal,
    pub(super) jumlah_kredit: i64,
    pub(super) jumlah_foto: i64,
    pub(super) nomor_sertifikat: Option<String>,
    pub(super) luas_tanah: Option<Decimal>,
    pub(super) alamat: Option<String>,
    pub(super) rt: Option<String>,
    pub(super) rw: Option<String>,
    pub(super) tanah_atas_nama: Option<String>,
    pub(super) desa: Option<String>,
    pub(super) kecamatan: Option<String>,
    pub(super) kabupaten: Option<String>,
    pub(super) provinsi: Option<String>,
    pub(super) nomor_polisi: Option<String>,
    pub(super) merk: Option<String>,
    pub(super) tipe: Option<String>,
    pub(super) tahun_pembuatan: Option<i16>,
    pub(super) kendaraan_atas_nama: Option<String>,
    pub(super) kios_nomor: Option<String>,
    pub(super) kios_lokasi: Option<String>,
    pub(super) kios_atas_nama: Option<String>,
    pub(super) sk_nomor: Option<String>,
    pub(super) sk_tanggal: Option<NaiveDate>,
    pub(super) golongan_jabatan: Option<String>,
    pub(super) sk_atas_nama: Option<String>,
    pub(super) nomor_rekening: Option<String>,
    pub(super) cc_atas_nama: Option<String>,
}

#[derive(Serialize)]
pub(super) struct CollateralRow {
    pub(super) id_agunan: String,
    pub(super) legacy_id_agunan: Option<String>,
    pub(super) kode_jenis: String,
    pub(super) nama_jenis: String,
    pub(super) bentuk: &'static str,
    pub(super) ringkasan: String,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_pasar: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_bank: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_appraisal_pasar: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_appraisal_likuidasi: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) nilai_diagunkan: Decimal,
    pub(super) paripasu: bool,
    pub(super) status: &'static str,
    pub(super) jumlah_foto: i64,
}

#[derive(Serialize)]
pub(super) struct ListOut {
    pub(super) items: Vec<CollateralRow>,
    #[serde(flatten)]
    pub(super) totals: Totals,
}

pub(super) fn format_summary(shape: &str, r: &ListRow) -> String {
    let s = |o: &Option<String>| o.clone().unwrap_or_default();
    let num = |d: &Option<Decimal>| d.map(|v| v.normalize().to_string()).unwrap_or_default();
    match shape {
        "TANAH_BANGUNAN" => {
            let mut location_parts = Vec::new();
            if let Some(a) = r.alamat.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                location_parts.push(format!("di {a}"));
            }
            if let Some(v) = r.rt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                location_parts.push(format!("RT.{v}"));
            }
            if let Some(v) = r.rw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                location_parts.push(format!("RW.{v}"));
            }
            if let Some(v) = r.desa.as_deref() {
                location_parts.push(format!("Ds. {v}"));
            }
            if let Some(v) = r.kecamatan.as_deref() {
                location_parts.push(format!("Kec. {v}"));
            }
            if let Some(v) = r.kabupaten.as_deref() {
                location_parts.push(format!("Kab. {v}"));
            }
            if let Some(v) = r.provinsi.as_deref() {
                location_parts.push(format!("Prop. {v}"));
            }
            let suffix = if location_parts.is_empty() {
                String::new()
            } else {
                format!(" Lokasi {}", location_parts.join(" "))
            };
            format!(
                "{} No. {} Luas {} M2 Atas Nama {}{}",
                r.nama_jenis,
                s(&r.nomor_sertifikat),
                num(&r.luas_tanah),
                s(&r.tanah_atas_nama),
                suffix
            )
        }
        "KENDARAAN" => format!(
            "{} No. Polisi {} Merk {} Tipe {} Tahun {} Atas Nama {}",
            r.nama_jenis,
            s(&r.nomor_polisi),
            s(&r.merk),
            s(&r.tipe),
            r.tahun_pembuatan.map(|v| v.to_string()).unwrap_or_default(),
            s(&r.kendaraan_atas_nama)
        ),
        "KIOS" => format!(
            "{} No. {} Lokasi {} Atas Nama {}",
            r.nama_jenis,
            s(&r.kios_nomor),
            s(&r.kios_lokasi),
            s(&r.kios_atas_nama)
        ),
        "TABUNGAN_DEPOSITO" => format!(
            "{} No. Rekening {} Atas Nama {}",
            r.nama_jenis,
            s(&r.nomor_rekening),
            s(&r.cc_atas_nama)
        ),
        _ => format!(
            "{} No. {} Tanggal {} {} Atas Nama {}",
            r.nama_jenis,
            s(&r.sk_nomor),
            r.sk_tanggal.map(|v| v.to_string()).unwrap_or_default(),
            s(&r.golongan_jabatan),
            s(&r.sk_atas_nama)
        ),
    }
}

pub(super) async fn credit_limit_of(pool: &PgPool, credit_id: &str) -> ApiResult<Decimal> {
    sqlx::query_scalar::<_, Decimal>(
        "SELECT plafon FROM permohonan_kredit WHERE id_kredit = $1 AND deleted_at IS NULL",
    )
    .bind(credit_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Kredit tidak ditemukan."))
}

pub(super) async fn compute_totals(
    pool: &PgPool,
    credit_id: &str,
    credit_limit: Decimal,
) -> ApiResult<Totals> {
    let row = sqlx::query_as::<_, TotalsRow>(
        "SELECT count(*)::bigint AS total,
                coalesce(sum(a.nilai_pasar), 0)        AS total_nilai_pasar,
                coalesce(sum(a.nilai_bank), 0)         AS total_nilai_bank,
                coalesce(sum(ak.nilai_diagunkan), 0)   AS total_nilai_diagunkan
           FROM agunan_kredit ak
           JOIN agunan a ON a.id_agunan = ak.id_agunan AND a.deleted_at IS NULL
          WHERE ak.id_kredit = $1",
    )
    .bind(credit_id)
    .fetch_one(pool)
    .await?;

    let ltv = if row.total_nilai_diagunkan > Decimal::ZERO {
        (credit_limit / row.total_nilai_diagunkan * Decimal::from(100)).round_dp(2)
    } else {
        Decimal::ZERO
    };
    Ok(Totals {
        total: row.total,
        total_nilai_pasar: row.total_nilai_pasar,
        total_nilai_bank: row.total_nilai_bank,
        total_nilai_diagunkan: row.total_nilai_diagunkan,
        plafon: credit_limit,
        ltv,
        ltv_max: LTV_MAX,
        deviasi_ltv: ltv > LTV_MAX,
    })
}

pub(super) async fn list_collateral(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(credit_id): Path<String>,
    Query(params): Query<PageParams>,
) -> ApiResult<Json<ListOut>> {
    let page = params.resolve()?;
    let credit_limit = credit_limit_of(&st.pool, &credit_id).await?;
    let totals = compute_totals(&st.pool, &credit_id, credit_limit).await?;

    let rows = sqlx::query_as::<_, ListRow>(
        "SELECT a.id_agunan, a.legacy_id_agunan, a.kode_jenis,
                j.nama AS nama_jenis, j.kelompok,
                a.nilai_pasar, a.nilai_bank,
                a.nilai_appraisal_pasar, a.nilai_appraisal_likuidasi,
                ak.nilai_diagunkan,
                (SELECT count(*) FROM agunan_kredit x
                  WHERE x.id_agunan = a.id_agunan) AS jumlah_kredit,
                (SELECT count(*) FROM foto f
                  WHERE f.entitas = 'AGUNAN' AND f.entitas_id = a.id_agunan
                    AND f.deleted_at IS NULL) AS jumlah_foto,
                t.nomor_sertifikat, t.luas_tanah, t.alamat, t.rt, t.rw,
                t.atas_nama AS tanah_atas_nama,
                d.nama AS desa, kc.nama AS kecamatan,
                kb.nama AS kabupaten, pr.nama AS provinsi,
                kd.nomor_polisi, kd.merk, kd.tipe, kd.tahun_pembuatan,
                kd.atas_nama AS kendaraan_atas_nama,
                ks.nomor AS kios_nomor, ks.lokasi AS kios_lokasi,
                ks.atas_nama AS kios_atas_nama,
                sk.nomor AS sk_nomor, sk.tanggal AS sk_tanggal,
                sk.golongan_jabatan, sk.atas_nama AS sk_atas_nama,
                cc.nomor_rekening, cc.atas_nama AS cc_atas_nama
           FROM agunan a
           JOIN ref_jenis_agunan j ON j.kode = a.kode_jenis
           JOIN agunan_kredit ak ON ak.id_agunan = a.id_agunan AND ak.id_kredit = $1
           LEFT JOIN agunan_tanah t ON t.id_agunan = a.id_agunan
           LEFT JOIN ref_desa d ON d.kode = t.kode_desa
           LEFT JOIN ref_kecamatan kc ON kc.kode = t.kode_kecamatan
           LEFT JOIN ref_kabupaten kb ON kb.kode = t.kode_kabupaten
           LEFT JOIN ref_provinsi pr ON pr.kode = t.kode_provinsi
           LEFT JOIN agunan_kendaraan kd ON kd.id_agunan = a.id_agunan
           LEFT JOIN agunan_kios ks ON ks.id_agunan = a.id_agunan
           LEFT JOIN agunan_sk sk ON sk.id_agunan = a.id_agunan
           LEFT JOIN agunan_cash_collateral cc ON cc.id_agunan = a.id_agunan
          WHERE a.deleted_at IS NULL
          ORDER BY a.created_at, a.id_agunan
          LIMIT $2 OFFSET $3",
    )
    .bind(&credit_id)
    .bind(page.per_page)
    .bind(page.offset)
    .fetch_all(&st.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| {
            let shape = shape_of(&r.kelompok, &r.kode_jenis);
            CollateralRow {
                id_agunan: r.id_agunan.clone(),
                legacy_id_agunan: r.legacy_id_agunan.clone(),
                kode_jenis: r.kode_jenis.clone(),
                nama_jenis: r.nama_jenis.clone(),
                bentuk: shape,
                ringkasan: format_summary(shape, &r),
                nilai_pasar: r.nilai_pasar,
                nilai_bank: r.nilai_bank,
                nilai_appraisal_pasar: r.nilai_appraisal_pasar,
                nilai_appraisal_likuidasi: r.nilai_appraisal_likuidasi,
                nilai_diagunkan: r.nilai_diagunkan,
                paripasu: r.jumlah_kredit > 1,
                status: "DIAGUNKAN",
                jumlah_foto: r.jumlah_foto,
            }
        })
        .collect();

    Ok(Json(ListOut { items, totals }))
}

pub(super) async fn collateral_summary(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(credit_id): Path<String>,
) -> ApiResult<Json<Totals>> {
    let credit_limit = credit_limit_of(&st.pool, &credit_id).await?;
    Ok(Json(
        compute_totals(&st.pool, &credit_id, credit_limit).await?,
    ))
}
