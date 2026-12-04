//! Pendamping list, create, and delete. Scope is the applicant CIF.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct PendampingRow {
    pub(super) debitur_cif: String,
    pub(super) pendamping_cif: String,
    pub(super) nama_sesuai_id: String,
    pub(super) alamat: Option<String>,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) desa: Option<String>,
    pub(super) kecamatan: Option<String>,
    pub(super) kabupaten: Option<String>,
    pub(super) provinsi: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct PendampingItem {
    pub(super) debitur_cif: String,
    pub(super) pendamping_cif: String,
    pub(super) nama_sesuai_id: String,
    pub(super) detail: String,
    pub(super) created_at: DateTime<Utc>,
}

impl PendampingRow {
    fn detail(&self) -> String {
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

    fn into_item(self) -> PendampingItem {
        PendampingItem {
            detail: self.detail(),
            debitur_cif: self.debitur_cif,
            pendamping_cif: self.pendamping_cif,
            nama_sesuai_id: self.nama_sesuai_id,
            created_at: self.created_at,
        }
    }
}

const SELECT: &str = "SELECT p.debitur_cif, p.pendamping_cif, d.nama_sesuai_id,
            d.alamat, d.rt, d.rw,
            desa.nama AS desa, kec.nama AS kecamatan, kab.nama AS kabupaten,
            prov.nama AS provinsi, p.created_at
       FROM debitur_pendamping p
       JOIN debitur d ON d.cif = p.pendamping_cif
       LEFT JOIN ref_desa desa ON desa.kode = d.kode_desa
       LEFT JOIN ref_kecamatan kec ON kec.kode = d.kode_kecamatan
       LEFT JOIN ref_kabupaten kab ON kab.kode = d.kode_kabupaten
       LEFT JOIN ref_provinsi prov ON prov.kode = d.kode_provinsi";

pub(super) async fn list_pendamping(
    State(st): State<AppState>,
    user: AuthUser,
    Path(cif): Path<String>,
) -> ApiResult<Json<List<PendampingItem>>> {
    user.require_role_exact(&READ_ROLES)?;
    if !valid_cif(&cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    ensure_debitur(&st, &cif).await?;

    let rows = sqlx::query_as::<_, PendampingRow>(&format!(
        "{SELECT} WHERE p.debitur_cif=$1 ORDER BY d.nama_sesuai_id, p.pendamping_cif"
    ))
    .bind(&cif)
    .fetch_all(&st.pool)
    .await?;

    let total = rows.len() as i64;
    let page = Page {
        page: 1,
        per_page: total.max(1),
        offset: 0,
    };
    Ok(Json(List::new(
        rows.into_iter().map(PendampingRow::into_item).collect(),
        total,
        &page,
    )))
}

pub(super) async fn create_pendamping(
    State(st): State<AppState>,
    user: AuthUser,
    Path(cif): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<PendampingItem>)> {
    user.require_role_exact(&WRITE_ROLES)?;
    let d = parse_pendamping(&cif, body)?;
    ensure_debitur(&st, &cif).await?;
    if let Err(e) = ensure_debitur(&st, &d.pendamping_cif).await {
        if e.code.status() == StatusCode::NOT_FOUND {
            return Err(ApiError::unprocessable(
                "CIF belum terdaftar sebagai debitur. Daftarkan debitur lebih dahulu.",
            )
            .field("pendamping_cif", "belum terdaftar sebagai debitur"));
        }
        return Err(e);
    }

    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "INSERT INTO debitur_pendamping (debitur_cif, pendamping_cif, created_by)
         VALUES ($1,$2,$3)
         ON CONFLICT (debitur_cif, pendamping_cif) DO UPDATE SET updated_at=now()",
    )
    .bind(&d.debitur_cif)
    .bind(&d.pendamping_cif)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let rel_id = format!("{}|{}", d.debitur_cif, d.pendamping_cif);
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPSERT",
        "debitur_pendamping",
        Some(&rel_id),
        Some(json!({"pendamping_cif": d.pendamping_cif})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, PendampingRow>(&format!(
        "{SELECT} WHERE p.debitur_cif=$1 AND p.pendamping_cif=$2"
    ))
    .bind(&d.debitur_cif)
    .bind(&d.pendamping_cif)
    .fetch_one(&st.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into_item())))
}

pub(super) async fn delete_pendamping(
    State(st): State<AppState>,
    user: AuthUser,
    Path((cif, pendamping_cif)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    user.require_role_exact(&WRITE_ROLES)?;
    if !valid_cif(&cif) || !valid_cif(&pendamping_cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    let mut tx = st.pool.begin().await?;
    let res =
        sqlx::query("DELETE FROM debitur_pendamping WHERE debitur_cif=$1 AND pendamping_cif=$2")
            .bind(&cif)
            .bind(&pendamping_cif)
            .execute(&mut *tx)
            .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Relasi pendamping tidak ditemukan."));
    }
    let rel_id = format!("{cif}|{pendamping_cif}");
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "debitur_pendamping",
        Some(&rel_id),
        None,
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
