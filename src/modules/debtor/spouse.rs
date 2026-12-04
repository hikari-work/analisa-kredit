//! DEB-4..7.

use super::*;

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct SpouseRow {
    pub(super) pasangan_cif: String,
    pub(super) nama_sesuai_id: String,
    pub(super) pekerjaan: Option<String>,
    pub(super) pekerjaan_nama: Option<String>,
    #[serde(serialize_with = "num_str")]
    pub(super) status_pasangan: String,
    pub(super) status_pasangan_nama: Option<String>,
    pub(super) nomor_akta_perkawinan: String,
}

#[derive(Serialize)]
pub(super) struct SpouseRef {
    pub(super) cif: String,
    pub(super) nama_sesuai_id: String,
}

#[derive(Serialize)]
pub(super) struct SpouseResponse {
    pub(super) debitur_cif: String,
    pub(super) pasangan_cif: String,
    pub(super) jenis_relasi: String,
    pub(super) status_pasangan: i16,
    pub(super) nomor_akta_perkawinan: String,
    pub(super) pasangan: SpouseRef,
}

pub(super) struct SpouseData {
    pub(super) cif: String,
    pub(super) nama_sesuai_id: String,
    pub(super) tempat_lahir: String,
    pub(super) tanggal_lahir: NaiveDate,
    pub(super) status_pasangan: String,
    pub(super) pekerjaan: String,
    pub(super) detail_pekerjaan: String,
    pub(super) alamat: String,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) kode_provinsi: String,
    pub(super) kode_kabupaten: String,
    pub(super) kode_kecamatan: String,
    pub(super) kode_desa: String,
    pub(super) nomor_akta_perkawinan: String,
}

pub(super) fn take(m: &mut Map<String, Value>, field: &str) -> ApiResult<Value> {
    m.remove(field).ok_or_else(|| bad(field, "wajib diisi"))
}

pub(super) fn parse_spouse(mut m: Map<String, Value>) -> ApiResult<SpouseData> {
    let cif = req_text(take(&mut m, "pasangan_cif")?, "pasangan_cif")?;
    if !valid_cif(&cif) {
        return Err(bad("pasangan_cif", "harus 16 digit"));
    }
    let birth_date = date(take(&mut m, "tanggal_lahir")?, "tanggal_lahir")?;
    if birth_date > Utc::now().date_naive() {
        return Err(bad("tanggal_lahir", "tidak boleh masa depan"));
    }
    let spouse_status = req_text(take(&mut m, "status_pasangan")?, "status_pasangan")?;
    if spouse_status != "1" && spouse_status != "2" {
        return Err(bad("status_pasangan", "harus 1 atau 2"));
    }
    let rt = req_text(take(&mut m, "rt")?, "rt")?;
    if !valid_3digit(&rt) {
        return Err(bad("rt", "harus tepat 3 digit"));
    }
    let rw = req_text(take(&mut m, "rw")?, "rw")?;
    if !valid_3digit(&rw) {
        return Err(bad("rw", "harus tepat 3 digit"));
    }
    Ok(SpouseData {
        cif,
        nama_sesuai_id: req_text(take(&mut m, "nama_sesuai_id")?, "nama_sesuai_id")?,
        tempat_lahir: req_text(take(&mut m, "tempat_lahir")?, "tempat_lahir")?,
        tanggal_lahir: birth_date,
        status_pasangan: spouse_status,
        pekerjaan: req_text(take(&mut m, "pekerjaan")?, "pekerjaan")?,
        detail_pekerjaan: req_text(take(&mut m, "detail_pekerjaan")?, "detail_pekerjaan")?,
        alamat: req_text(take(&mut m, "alamat")?, "alamat")?,
        rt,
        rw,
        kode_provinsi: req_text(take(&mut m, "kode_provinsi")?, "kode_provinsi")?,
        kode_kabupaten: req_text(take(&mut m, "kode_kabupaten")?, "kode_kabupaten")?,
        kode_kecamatan: req_text(take(&mut m, "kode_kecamatan")?, "kode_kecamatan")?,
        kode_desa: req_text(take(&mut m, "kode_desa")?, "kode_desa")?,
        nomor_akta_perkawinan: req_text(
            take(&mut m, "nomor_akta_perkawinan")?,
            "nomor_akta_perkawinan",
        )?,
    })
}

pub(super) async fn check_spouse_region(st: &AppState, d: &SpouseData) -> ApiResult<()> {
    let p = Profile {
        kode_provinsi: d.kode_provinsi.clone(),
        kode_kabupaten: d.kode_kabupaten.clone(),
        kode_kecamatan: d.kode_kecamatan.clone(),
        kode_desa: d.kode_desa.clone(),
        ..blank_profile()
    };
    check_region(st, &p).await
}

pub(super) async fn upsert_spouse_debtor(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    d: &SpouseData,
    actor: uuid::Uuid,
) -> Result<(), sqlx::Error> {
    let age = compute_age(d.tanggal_lahir, Utc::now().date_naive());
    sqlx::query(
        "INSERT INTO debitur (cif, nama_sesuai_id, tempat_lahir, tanggal_lahir, umur, rt, rw,
             kode_provinsi, kode_kabupaten, kode_kecamatan, kode_desa, pekerjaan,
             detail_pekerjaan, alamat, updated_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
         ON CONFLICT (cif) DO UPDATE SET
             nama_sesuai_id=EXCLUDED.nama_sesuai_id,
             tempat_lahir=EXCLUDED.tempat_lahir,
             tanggal_lahir=EXCLUDED.tanggal_lahir,
             umur=EXCLUDED.umur,
             rt=EXCLUDED.rt,
             rw=EXCLUDED.rw,
             kode_provinsi=EXCLUDED.kode_provinsi,
             kode_kabupaten=EXCLUDED.kode_kabupaten,
             kode_kecamatan=EXCLUDED.kode_kecamatan,
             kode_desa=EXCLUDED.kode_desa,
             pekerjaan=EXCLUDED.pekerjaan,
             detail_pekerjaan=EXCLUDED.detail_pekerjaan,
             alamat=EXCLUDED.alamat,
             updated_by=EXCLUDED.updated_by",
    )
    .bind(&d.cif)
    .bind(&d.nama_sesuai_id)
    .bind(&d.tempat_lahir)
    .bind(d.tanggal_lahir)
    .bind(age)
    .bind(&d.rt)
    .bind(&d.rw)
    .bind(&d.kode_provinsi)
    .bind(&d.kode_kabupaten)
    .bind(&d.kode_kecamatan)
    .bind(&d.kode_desa)
    .bind(&d.pekerjaan)
    .bind(&d.detail_pekerjaan)
    .bind(&d.alamat)
    .bind(actor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) fn spouse_response(debtor_cif: &str, d: &SpouseData) -> SpouseResponse {
    SpouseResponse {
        debitur_cif: debtor_cif.to_string(),
        pasangan_cif: d.cif.clone(),
        jenis_relasi: "PASANGAN".into(),
        status_pasangan: d.status_pasangan.parse().unwrap_or(1),
        nomor_akta_perkawinan: d.nomor_akta_perkawinan.clone(),
        pasangan: SpouseRef {
            cif: d.cif.clone(),
            nama_sesuai_id: d.nama_sesuai_id.clone(),
        },
    }
}

pub(super) async fn list_spouses(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(cif): Path<String>,
) -> ApiResult<Json<List<SpouseRow>>> {
    ensure_debtor(&st, &cif).await?;
    let rows = sqlx::query_as::<_, SpouseRow>(
        "SELECT p.pasangan_cif, d.nama_sesuai_id, d.pekerjaan,
                po.nama AS pekerjaan_nama,
                p.status_pasangan,
                ops.nama AS status_pasangan_nama,
                p.nomor_akta_perkawinan
           FROM debitur_pasangan p
           JOIN debitur d ON d.cif = p.pasangan_cif
           LEFT JOIN ref_opsi po ON po.domain='pekerjaan' AND po.kode = d.pekerjaan
           LEFT JOIN ref_opsi ops ON ops.domain='status_pasangan' AND ops.kode = p.status_pasangan
          WHERE p.debitur_cif=$1
          ORDER BY d.nama_sesuai_id, p.pasangan_cif",
    )
    .bind(&cif)
    .fetch_all(&st.pool)
    .await?;
    let total = rows.len() as i64;
    let page = Page {
        page: 1,
        per_page: 25,
        offset: 0,
    };
    Ok(Json(List::new(rows, total, &page)))
}

pub(super) async fn create_spouse(
    State(st): State<AppState>,
    user: AuthUser,
    Path(cif): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<SpouseResponse>)> {
    user.require_role(&["ADMIN", "AO"])?;
    let d = parse_spouse(body)?;
    if d.cif == cif {
        return Err(
            ApiError::unprocessable("Pasangan tidak boleh debitur itu sendiri.")
                .field("pasangan_cif", "tidak boleh sama dengan cif"),
        );
    }
    ensure_debtor(&st, &cif).await?;
    check_spouse_region(&st, &d).await?;

    let mut tx = st.pool.begin().await?;
    upsert_spouse_debtor(&mut tx, &d, user.id).await?;
    let rel = sqlx::query(
        "INSERT INTO debitur_pasangan (debitur_cif, pasangan_cif, status_pasangan, nomor_akta_perkawinan)
         VALUES ($1,$2,$3,$4) ON CONFLICT (debitur_cif, pasangan_cif) DO NOTHING",
    )
    .bind(&cif)
    .bind(&d.cif)
    .bind(&d.status_pasangan)
    .bind(&d.nomor_akta_perkawinan)
    .execute(&mut *tx)
    .await?;
    if rel.rows_affected() == 0 {
        return Err(ApiError::conflict("Relasi pasangan sudah ada."));
    }
    let rel_id = format!("{cif}-{}", d.cif);
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "debitur_pasangan",
        Some(&rel_id),
        Some(json!({
            "debitur_cif": cif,
            "pasangan_cif": d.cif,
            "status_pasangan": d.status_pasangan,
            "nomor_akta_perkawinan": d.nomor_akta_perkawinan,
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(spouse_response(&cif, &d))))
}

pub(super) async fn update_spouse(
    State(st): State<AppState>,
    user: AuthUser,
    Path((cif, spouse_cif)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<SpouseResponse>> {
    user.require_role(&["ADMIN", "AO"])?;
    let d = parse_spouse(body)?;
    if d.cif != spouse_cif {
        return Err(ApiError::unprocessable("pasangan_cif tidak sesuai path.")
            .field("pasangan_cif", "harus sama dengan path"));
    }
    if d.cif == cif {
        return Err(
            ApiError::unprocessable("Pasangan tidak boleh debitur itu sendiri.")
                .field("pasangan_cif", "tidak boleh sama dengan cif"),
        );
    }

    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM debitur_pasangan WHERE debitur_cif=$1 AND pasangan_cif=$2")
            .bind(&cif)
            .bind(&spouse_cif)
            .fetch_optional(&st.pool)
            .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Relasi pasangan tidak ditemukan."));
    }
    check_spouse_region(&st, &d).await?;

    let mut tx = st.pool.begin().await?;
    upsert_spouse_debtor(&mut tx, &d, user.id).await?;
    sqlx::query(
        "UPDATE debitur_pasangan SET status_pasangan=$3, nomor_akta_perkawinan=$4
          WHERE debitur_cif=$1 AND pasangan_cif=$2",
    )
    .bind(&cif)
    .bind(&spouse_cif)
    .bind(&d.status_pasangan)
    .bind(&d.nomor_akta_perkawinan)
    .execute(&mut *tx)
    .await?;
    let rel_id = format!("{cif}-{spouse_cif}");
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "debitur_pasangan",
        Some(&rel_id),
        Some(json!({
            "status_pasangan": d.status_pasangan,
            "nomor_akta_perkawinan": d.nomor_akta_perkawinan,
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(spouse_response(&cif, &d)))
}

pub(super) async fn delete_spouse(
    State(st): State<AppState>,
    user: AuthUser,
    Path((cif, spouse_cif)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    user.require_role(&["ADMIN", "AO"])?;
    let mut tx = st.pool.begin().await?;
    let res = sqlx::query("DELETE FROM debitur_pasangan WHERE debitur_cif=$1 AND pasangan_cif=$2")
        .bind(&cif)
        .bind(&spouse_cif)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Relasi pasangan tidak ditemukan."));
    }
    let rel_id = format!("{cif}-{spouse_cif}");
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "debitur_pasangan",
        Some(&rel_id),
        None,
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
