//! Penjamin list, create, and delete. Scope is one credit application.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct PenjaminRow {
    pub(super) id_kredit: String,
    pub(super) cif_penjamin: String,
    pub(super) nilai_jaminan: Decimal,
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
pub(super) struct PenjaminItem {
    pub(super) id_kredit: String,
    pub(super) cif_penjamin: String,
    #[serde(serialize_with = "dec")]
    pub(super) nilai_jaminan: Decimal,
    pub(super) nama_sesuai_id: String,
    pub(super) detail: String,
    pub(super) created_at: DateTime<Utc>,
}

fn dec<S: serde::Serializer>(v: &Decimal, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(v.to_f64().unwrap_or(0.0))
}

impl PenjaminRow {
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

    fn into_item(self) -> PenjaminItem {
        PenjaminItem {
            detail: self.detail(),
            id_kredit: self.id_kredit,
            cif_penjamin: self.cif_penjamin,
            nilai_jaminan: self.nilai_jaminan,
            nama_sesuai_id: self.nama_sesuai_id,
            created_at: self.created_at,
        }
    }
}

const SELECT: &str = "SELECT p.id_kredit, p.cif_penjamin, p.nilai_jaminan,
            d.nama_sesuai_id, d.alamat, d.rt, d.rw,
            desa.nama AS desa, kec.nama AS kecamatan, kab.nama AS kabupaten,
            prov.nama AS provinsi, p.created_at
       FROM permohonan_penjamin p
       JOIN debitur d ON d.cif = p.cif_penjamin
       LEFT JOIN ref_desa desa ON desa.kode = d.kode_desa
       LEFT JOIN ref_kecamatan kec ON kec.kode = d.kode_kecamatan
       LEFT JOIN ref_kabupaten kab ON kab.kode = d.kode_kabupaten
       LEFT JOIN ref_provinsi prov ON prov.kode = d.kode_provinsi";

pub(super) async fn list_penjamin(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id_kredit): Path<String>,
) -> ApiResult<Json<List<PenjaminItem>>> {
    user.require_role_exact(&READ_ROLES)?;
    ensure_credit(&st, &id_kredit).await?;

    let rows = sqlx::query_as::<_, PenjaminRow>(&format!(
        "{SELECT} WHERE p.id_kredit=$1 ORDER BY d.nama_sesuai_id, p.cif_penjamin"
    ))
    .bind(&id_kredit)
    .fetch_all(&st.pool)
    .await?;

    let total = rows.len() as i64;
    let page = Page {
        page: 1,
        per_page: total.max(1),
        offset: 0,
    };
    Ok(Json(List::new(
        rows.into_iter().map(PenjaminRow::into_item).collect(),
        total,
        &page,
    )))
}

pub(super) async fn create_penjamin(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id_kredit): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<PenjaminItem>)> {
    user.require_role_exact(&WRITE_ROLES)?;
    let d = parse_penjamin(&id_kredit, body)?;
    ensure_credit(&st, &id_kredit).await?;
    if let Err(e) = ensure_debitur(&st, &d.cif_penjamin).await {
        if e.code.status() == StatusCode::NOT_FOUND {
            return Err(ApiError::unprocessable(
                "CIF belum terdaftar sebagai debitur. Daftarkan debitur lebih dahulu.",
            )
            .field("cif_penjamin", "belum terdaftar sebagai debitur"));
        }
        return Err(e);
    }

    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "INSERT INTO permohonan_penjamin (id_kredit, cif_penjamin, nilai_jaminan, created_by)
         VALUES ($1,$2,$3,$4)
         ON CONFLICT (id_kredit, cif_penjamin) DO UPDATE SET
             nilai_jaminan=EXCLUDED.nilai_jaminan,
             updated_at=now()",
    )
    .bind(&d.id_kredit)
    .bind(&d.cif_penjamin)
    .bind(d.nilai_jaminan)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let rel_id = format!("{}|{}", d.id_kredit, d.cif_penjamin);
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPSERT",
        "permohonan_penjamin",
        Some(&rel_id),
        Some(json!({
            "cif_penjamin": d.cif_penjamin,
            "nilai_jaminan": d.nilai_jaminan,
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let row = sqlx::query_as::<_, PenjaminRow>(&format!(
        "{SELECT} WHERE p.id_kredit=$1 AND p.cif_penjamin=$2"
    ))
    .bind(&d.id_kredit)
    .bind(&d.cif_penjamin)
    .fetch_one(&st.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into_item())))
}

pub(super) async fn delete_penjamin(
    State(st): State<AppState>,
    user: AuthUser,
    Path((id_kredit, cif_penjamin)): Path<(String, String)>,
    headers: HeaderMap,
) -> ApiResult<StatusCode> {
    user.require_role_exact(&WRITE_ROLES)?;
    if !valid_cif(&cif_penjamin) {
        return Err(bad("cif_penjamin", "harus 16 digit"));
    }
    let mut tx = st.pool.begin().await?;
    let res = sqlx::query("DELETE FROM permohonan_penjamin WHERE id_kredit=$1 AND cif_penjamin=$2")
        .bind(&id_kredit)
        .bind(&cif_penjamin)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found("Relasi penjamin tidak ditemukan."));
    }
    let rel_id = format!("{id_kredit}|{cif_penjamin}");
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "permohonan_penjamin",
        Some(&rel_id),
        None,
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
