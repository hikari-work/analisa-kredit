//! Login, refresh rotation with reuse detection, and logout.

use super::*;

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub(super) struct UserResponse {
    pub(super) id: Uuid,
    pub(super) username: String,
    pub(super) nama: String,
    pub(super) role: String,
    pub(super) kode_kantor: String,
    pub(super) must_change_password: bool,
}

#[derive(Serialize)]
pub(super) struct LoginResponse {
    pub(super) access_token: String,
    pub(super) token_type: &'static str,
    pub(super) expires_in: i64,
    pub(super) pengguna: UserResponse,
}

pub async fn login(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Response> {
    if body.username.len() < 3 || body.username.len() > 32 || body.password.is_empty() {
        return Err(ApiError::validation("Username atau password tidak valid."));
    }

    let ip = audit::client_ip(&headers);
    {
        let mut limiter = st.rate.lock().unwrap();
        if !limiter.hit(
            &rate_key("login", &headers, &body.username),
            5,
            Duration::from_secs(60),
        ) || !limiter.hit(
            &rate_key("login-ip", &headers, ""),
            20,
            Duration::from_secs(60),
        ) {
            return Err(ApiError::new(
                crate::error::Code::RateLimited,
                "Terlalu banyak percobaan, coba lagi nanti.",
            ));
        }
    }

    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, username, password_hash, nama, role, kode_kantor, kode_wilayah,
                aktif, must_change_password, failed_attempts, locked_until
           FROM pengguna WHERE username = $1 AND deleted_at IS NULL",
    )
    .bind(&body.username)
    .fetch_optional(&st.pool)
    .await?;

    let now = Utc::now();
    let Some(row) = row else {
        verify_password(&body.password, dummy_hash());
        audit::log(
            &st.pool,
            None,
            &body.username,
            "LOGIN_FAILED",
            "pengguna",
            None,
            Some(json!({"username": body.username, "alasan": "tidak_ada"})),
            ip.as_deref(),
        )
        .await?;
        return Err(ApiError::unauthorized());
    };

    if row.locked_until.map(|t| t > now).unwrap_or(false) {
        audit::log(
            &st.pool,
            Some(row.id),
            &row.username,
            "LOGIN_LOCKED",
            "pengguna",
            Some(&row.id.to_string()),
            Some(json!({"locked_until": row.locked_until})),
            ip.as_deref(),
        )
        .await?;
        return Err(ApiError::unauthorized());
    }
    if !row.aktif {
        return Err(ApiError::unauthorized());
    }
    if !verify_password(&body.password, &row.password_hash) {
        let attempts = row.failed_attempts + 1;
        let locked = if attempts >= 10 {
            Some(now + chrono::Duration::minutes(15))
        } else {
            None
        };
        sqlx::query("UPDATE pengguna SET failed_attempts=$2, locked_until=$3 WHERE id=$1")
            .bind(row.id)
            .bind(attempts)
            .bind(locked)
            .execute(&st.pool)
            .await?;
        audit::log(
            &st.pool,
            Some(row.id),
            &row.username,
            "LOGIN_FAILED",
            "pengguna",
            Some(&row.id.to_string()),
            Some(json!({"alasan": "password"})),
            ip.as_deref(),
        )
        .await?;
        return Err(ApiError::unauthorized());
    }

    sqlx::query("UPDATE pengguna SET failed_attempts=0, locked_until=NULL WHERE id=$1")
        .bind(row.id)
        .execute(&st.pool)
        .await?;

    let u = row.summary();
    let access = issue_access(&st.cfg.jwt_secret, &u)?;
    let rt = random_token();
    let csrf = random_token();
    sqlx::query(
        "INSERT INTO refresh_token (pengguna_id, family_id, token_hash, expires_at, ip, user_agent)
         VALUES ($1,$2,$3,now() + make_interval(secs => $4), $5::inet, $6)",
    )
    .bind(u.id)
    .bind(Uuid::new_v4())
    .bind(sha256(&rt))
    .bind(REFRESH_TTL as f64)
    .bind(ip.as_deref())
    .bind(
        headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok()),
    )
    .execute(&st.pool)
    .await?;

    audit::log(
        &st.pool, Some(u.id), &u.username, "LOGIN_SUCCESS", "pengguna",
        Some(&u.id.to_string()), Some(json!({"ip": ip, "user_agent": headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok())})),
        ip.as_deref(),
    )
    .await?;

    Ok(attach_cookies(
        Json(login_response(access, &u)).into_response(),
        Some(&rt),
        Some(&csrf),
    ))
}

pub async fn refresh(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if !origin_ok(&st, &headers) || !csrf_ok(&headers) {
        return Err(ApiError::forbidden("CSRF/Origin tidak valid."));
    }
    {
        let mut limiter = st.rate.lock().unwrap();
        if !limiter.hit(
            &rate_key("refresh", &headers, ""),
            30,
            Duration::from_secs(60),
        ) {
            return Err(ApiError::new(
                crate::error::Code::RateLimited,
                "Terlalu banyak permintaan.",
            ));
        }
    }
    let raw = cookie(&headers, RT_COOKIE).ok_or_else(ApiError::unauthorized)?;
    let hash = sha256(raw);
    let ip = audit::client_ip(&headers);

    let mut tx = st.pool.begin().await?;
    let claimed: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
        "UPDATE refresh_token SET revoked_at=now()
          WHERE token_hash=$1 AND revoked_at IS NULL AND expires_at > now()
          RETURNING id, pengguna_id, family_id",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((old_id, user_id, family_id)) = claimed else {
        let existing: Option<(Uuid,)> =
            sqlx::query_as("SELECT family_id FROM refresh_token WHERE token_hash=$1")
                .bind(&hash)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some((fam,)) = existing {
            sqlx::query("UPDATE refresh_token SET revoked_at=now() WHERE family_id=$1 AND revoked_at IS NULL")
                .bind(fam)
                .execute(&mut *tx)
                .await?;
            audit::log(
                &mut *tx,
                None,
                "-",
                "REFRESH_REUSE",
                "refresh_token",
                None,
                Some(json!({"family_id": fam})),
                ip.as_deref(),
            )
            .await?;
        }
        tx.commit().await?;
        return Err(ApiError::unauthorized());
    };

    let row: UserRow = sqlx::query_as(
        "SELECT id, username, password_hash, nama, role, kode_kantor, kode_wilayah,
                aktif, must_change_password, failed_attempts, locked_until
           FROM pengguna WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(ApiError::unauthorized)?;
    if !row.aktif {
        sqlx::query(
            "UPDATE refresh_token SET revoked_at=now() WHERE family_id=$1 AND revoked_at IS NULL",
        )
        .bind(family_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Err(ApiError::unauthorized());
    }

    let u = row.summary();
    let access = issue_access(&st.cfg.jwt_secret, &u)?;
    let rt = random_token();
    let csrf = random_token();
    let new_id: (Uuid,) = sqlx::query_as(
        "INSERT INTO refresh_token (pengguna_id, family_id, token_hash, expires_at, ip, user_agent)
         VALUES ($1,$2,$3,now() + make_interval(secs => $4), $5::inet, $6) RETURNING id",
    )
    .bind(u.id)
    .bind(family_id)
    .bind(sha256(&rt))
    .bind(REFRESH_TTL as f64)
    .bind(ip.as_deref())
    .bind(
        headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok()),
    )
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE refresh_token SET replaced_by=$2 WHERE id=$1")
        .bind(old_id)
        .bind(new_id.0)
        .execute(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        Some(u.id),
        &u.username,
        "REFRESH",
        "refresh_token",
        None,
        Some(json!({"family_id": family_id})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(attach_cookies(
        Json(login_response(access, &u)).into_response(),
        Some(&rt),
        Some(&csrf),
    ))
}

pub async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if !origin_ok(&st, &headers) || !csrf_ok(&headers) {
        return Err(ApiError::forbidden("CSRF/Origin tidak valid."));
    }
    if let Some(raw) = cookie(&headers, RT_COOKIE) {
        sqlx::query(
            "UPDATE refresh_token SET revoked_at=now() WHERE token_hash=$1 AND revoked_at IS NULL",
        )
        .bind(sha256(raw))
        .execute(&st.pool)
        .await?;
    }
    Ok(clear_cookies(StatusCode::NO_CONTENT.into_response()))
}
