//! Me, change password, forgot password, reset password.

use super::*;

#[derive(Serialize)]
pub struct MeResponse {
    pub(super) id: Uuid,
    pub(super) username: String,
    pub(super) nama: String,
    pub(super) email: Option<String>,
    pub(super) no_hp: Option<String>,
    pub(super) role: String,
    pub(super) kode_kantor: String,
    pub(super) kode_wilayah: Option<String>,
    pub(super) must_change_password: bool,
}

pub async fn me(State(st): State<AppState>, user: AuthUser) -> ApiResult<Json<MeResponse>> {
    type MeRow = (
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
        Option<String>,
        bool,
    );
    let row: MeRow = sqlx::query_as(
        "SELECT username, nama, email::text, no_hp, role, kode_kantor, kode_wilayah, must_change_password
           FROM pengguna WHERE id=$1",
    )
    .bind(user.id)
    .fetch_one(&st.pool)
    .await?;
    Ok(Json(MeResponse {
        id: user.id,
        username: row.0,
        nama: row.1,
        email: row.2,
        no_hp: row.3,
        role: row.4,
        kode_kantor: row.5,
        kode_wilayah: row.6,
        must_change_password: row.7,
    }))
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub password_lama: String,
    pub password_baru: String,
}

pub async fn change_password(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordRequest>,
) -> ApiResult<StatusCode> {
    check_password_policy(&body.password_baru, &user.username)?;
    let (hash,): (String,) = sqlx::query_as("SELECT password_hash FROM pengguna WHERE id=$1")
        .bind(user.id)
        .fetch_one(&st.pool)
        .await?;
    if !verify_password(&body.password_lama, &hash) {
        return Err(ApiError::unauthorized());
    }
    if body.password_baru == body.password_lama {
        return Err(
            ApiError::validation("Password baru harus berbeda dari password lama.")
                .field("password_baru", "harus berbeda dari password lama"),
        );
    }
    let new_hash = hash_password(&body.password_baru)?;
    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE pengguna SET password_hash=$2, must_change_password=false WHERE id=$1")
        .bind(user.id)
        .bind(&new_hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE refresh_token SET revoked_at=now() WHERE pengguna_id=$1 AND revoked_at IS NULL",
    )
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "PASSWORD_CHANGED",
        "pengguna",
        Some(&user.id.to_string()),
        None,
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ForgotRequest {
    pub email: String,
}

pub async fn forgot_password(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ForgotRequest>,
) -> ApiResult<StatusCode> {
    if !body.email.contains('@') {
        return Err(
            ApiError::validation("Format email tidak valid.").field("email", "format salah")
        );
    }
    {
        let mut limiter = st.rate.lock().unwrap();
        if !limiter.hit(
            &rate_key("forgot", &headers, &body.email),
            3,
            Duration::from_secs(3600),
        ) {
            return Err(ApiError::new(
                crate::error::Code::RateLimited,
                "Terlalu banyak permintaan.",
            ));
        }
    }
    let token = random_token();
    sqlx::query(
        "UPDATE pengguna SET reset_token_hash=$2, reset_token_expires_at=now() + interval '30 minutes'
          WHERE email=$1 AND deleted_at IS NULL",
    )
    .bind(&body.email)
    .bind(sha256(&token))
    .execute(&st.pool)
    .await?;
    audit::log(
        &st.pool,
        None,
        "-",
        "PASSWORD_RESET_REQUESTED",
        "pengguna",
        None,
        Some(json!({"email": body.email})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct ResetRequest {
    pub token: String,
    pub password_baru: String,
}

pub async fn reset_password(
    State(st): State<AppState>,
    Json(body): Json<ResetRequest>,
) -> ApiResult<StatusCode> {
    if body.token.is_empty() {
        return Err(ApiError::unauthorized());
    }
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, username FROM pengguna
          WHERE reset_token_hash=$1 AND reset_token_expires_at > now() AND deleted_at IS NULL",
    )
    .bind(sha256(&body.token))
    .fetch_optional(&st.pool)
    .await?;
    let Some((id, username)) = row else {
        return Err(ApiError::unauthorized());
    };
    check_password_policy(&body.password_baru, &username)?;
    let new_hash = hash_password(&body.password_baru)?;
    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "UPDATE pengguna SET password_hash=$2, must_change_password=false,
                reset_token_hash=NULL, reset_token_expires_at=NULL
          WHERE id=$1",
    )
    .bind(id)
    .bind(&new_hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE refresh_token SET revoked_at=now() WHERE pengguna_id=$1 AND revoked_at IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        Some(id),
        &username,
        "PASSWORD_RESET",
        "pengguna",
        Some(&id.to_string()),
        None,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
