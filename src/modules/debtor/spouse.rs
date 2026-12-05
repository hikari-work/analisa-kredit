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
pub struct SpouseRef {
    pub(super) cif: String,
    pub(super) nama_sesuai_id: String,
}

#[derive(Serialize)]
pub struct SpouseResponse {
    pub(super) debitur_cif: String,
    pub(super) pasangan_cif: String,
    pub(super) jenis_relasi: String,
    pub(super) status_pasangan: i16,
    pub(super) nomor_akta_perkawinan: String,
    pub(super) pasangan: SpouseRef,
}

pub struct SpouseData {
    pub(super) cif: String,
    pub(super) status_pasangan: String,
    pub(super) nomor_akta_perkawinan: String,
}

pub(super) fn take(m: &mut Map<String, Value>, field: &str) -> ApiResult<Value> {
    m.remove(field).ok_or_else(|| bad(field, "wajib diisi"))
}

pub fn parse_spouse(mut m: Map<String, Value>) -> ApiResult<SpouseData> {
    let cif = req_text(take(&mut m, "pasangan_cif")?, "pasangan_cif")?;
    if !valid_cif(&cif) {
        return Err(bad("pasangan_cif", "harus 16 digit"));
    }
    let spouse_status = req_text(take(&mut m, "status_pasangan")?, "status_pasangan")?;
    if spouse_status != "1" && spouse_status != "2" {
        return Err(bad("status_pasangan", "harus 1 atau 2"));
    }
    let nomor_akta_perkawinan = req_text(
        take(&mut m, "nomor_akta_perkawinan")?,
        "nomor_akta_perkawinan",
    )?;
    Ok(SpouseData {
        cif,
        status_pasangan: spouse_status,
        nomor_akta_perkawinan,
    })
}

pub fn spouse_response(debtor_cif: &str, d: &SpouseData, pasangan_nama: &str) -> SpouseResponse {
    SpouseResponse {
        debitur_cif: debtor_cif.to_string(),
        pasangan_cif: d.cif.clone(),
        jenis_relasi: "PASANGAN".into(),
        status_pasangan: d.status_pasangan.parse().unwrap_or(1),
        nomor_akta_perkawinan: d.nomor_akta_perkawinan.clone(),
        pasangan: SpouseRef {
            cif: d.cif.clone(),
            nama_sesuai_id: pasangan_nama.to_string(),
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
    let pasangan_nama: Option<String> =
        sqlx::query_scalar("SELECT nama_sesuai_id FROM debitur WHERE cif=$1")
            .bind(&d.cif)
            .fetch_optional(&st.pool)
            .await?;
    let pasangan_nama = pasangan_nama.ok_or_else(|| {
        ApiError::unprocessable("Pasangan belum terdaftar sebagai debitur.")
            .field("pasangan_cif", "belum terdaftar sebagai debitur")
    })?;

    let mut tx = st.pool.begin().await?;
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

    Ok((
        StatusCode::CREATED,
        Json(spouse_response(&cif, &d, &pasangan_nama)),
    ))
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

    let pasangan_nama: Option<String> = sqlx::query_scalar(
        "SELECT d.nama_sesuai_id
           FROM debitur_pasangan p
           JOIN debitur d ON d.cif = p.pasangan_cif
          WHERE p.debitur_cif=$1 AND p.pasangan_cif=$2",
    )
    .bind(&cif)
    .bind(&spouse_cif)
    .fetch_optional(&st.pool)
    .await?;
    let pasangan_nama =
        pasangan_nama.ok_or_else(|| ApiError::not_found("Relasi pasangan tidak ditemukan."))?;

    let mut tx = st.pool.begin().await?;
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

    Ok(Json(spouse_response(&cif, &d, &pasangan_nama)))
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
