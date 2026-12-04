//! AKU-4: create.

use super::*;

#[derive(Deserialize)]
pub(super) struct CreateBody {
    #[serde(alias = "cif")]
    pub(super) id_debitur: Option<String>,
    pub(super) jenis_repayment: Option<String>,
    pub(super) periode_laporan: Option<String>,
    pub(super) id_kredit: Option<String>,
    pub(super) tahun: Option<i16>,
}

pub(super) async fn create(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<CreateBody>,
) -> ApiResult<(StatusCode, Json<AnalysisView>)> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    let cif = required_text(body.id_debitur, "id_debitur")?;
    if !cif_valid(&cif) {
        return Err(ApiError::validation("id_debitur harus 16 digit.")
            .field("id_debitur", "harus 16 digit"));
    }
    let kind = required_text(body.jenis_repayment, "jenis_repayment")?;
    let kind = kind_label(&kind)
        .ok_or_else(|| {
            ApiError::validation("jenis_repayment tidak valid.")
                .field("jenis_repayment", "harus 1..4")
        })?
        .to_string();
    let period = required_text(body.periode_laporan, "periode_laporan")?;
    let period = period_label(&period)
        .ok_or_else(|| {
            ApiError::validation("periode_laporan tidak valid.").field("periode_laporan", "harus 1")
        })?
        .to_string();
    if let Some(t) = body.tahun
        && !(2000..=2100).contains(&t)
    {
        return Err(
            ApiError::validation("tahun harus 2000..2100.").field("tahun", "harus 2000..2100")
        );
    }

    let debtor: Option<(String,)> = sqlx::query_as("SELECT cif FROM debitur WHERE cif=$1")
        .bind(&cif)
        .fetch_optional(&st.pool)
        .await?;
    if debtor.is_none() {
        return Err(
            ApiError::not_found("Debitur tidak ditemukan.").field("id_debitur", "tidak ditemukan")
        );
    }

    let credit_id = body
        .id_kredit
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(k) = &credit_id {
        let credit: Option<(String,)> = sqlx::query_as(
            "SELECT cif FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL",
        )
        .bind(k)
        .fetch_optional(&st.pool)
        .await?;
        match credit {
            None => {
                return Err(ApiError::not_found("Permohonan kredit tidak ditemukan.")
                    .field("id_kredit", "tidak ditemukan"));
            }
            Some((c,)) if c != cif => {
                return Err(ApiError::unprocessable("Kredit bukan milik debitur.")
                    .field("id_kredit", "bukan milik debitur"));
            }
            Some(_) => {}
        }
    }

    let mut tx = st.pool.begin().await?;
    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO analisa_keuangan
             (cif, id_kredit, jenis_repayment, periode_laporan, tahun, created_by, updated_by)
         VALUES ($1,$2,$3,$4,$5,$6,$6) RETURNING id",
    )
    .bind(&cif)
    .bind(&credit_id)
    .bind(&kind)
    .bind(&period)
    .bind(body.tahun)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "analisa_keuangan",
        Some(&id.to_string()),
        Some(json!({"after": {
            "cif": cif, "jenis_repayment": kind, "periode_laporan": period,
            "id_kredit": credit_id, "tahun": body.tahun
        }})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(fetch(&st.pool, id).await?)))
}
