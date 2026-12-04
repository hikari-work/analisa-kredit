//! Forced-password-change middleware and the bootstrap admin.

use super::*;

pub async fn password_guard(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if let Some(token) = bearer(req.headers())
        && let Ok(c) = verify(token, &st.cfg.jwt_secret)
    {
        let allowed = matches!(
            path.as_str(),
            "/api/v1/auth/me" | "/api/v1/auth/change-password" | "/api/v1/auth/logout"
        );
        if c.must_change_password && !allowed {
            return ApiError::forbidden("Password wajib diganti.").into_response();
        }
    }
    next.run(req).await
}

pub async fn ensure_bootstrap_admin(
    pool: &PgPool,
    cfg: &crate::config::Config,
) -> Result<(), String> {
    let existing: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM pengguna WHERE role='ADMIN' LIMIT 1")
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
    if existing.is_some() {
        return Ok(());
    }
    if cfg.bootstrap_admin_password.is_empty() {
        tracing::warn!("Tidak ada ADMIN dan BOOTSTRAP_ADMIN_PASSWORD kosong; admin tidak dibuat.");
        return Ok(());
    }
    let hash = hash_password(&cfg.bootstrap_admin_password)
        .map_err(|_| "Gagal membuat hash admin".to_string())?;
    sqlx::query(
        "INSERT INTO pengguna (username, password_hash, nama, role, kode_kantor, must_change_password)
         VALUES ($1,$2,$3,'ADMIN',$4,true)
         ON CONFLICT (username) DO NOTHING",
    )
    .bind(&cfg.bootstrap_admin_username)
    .bind(&hash)
    .bind(&cfg.bootstrap_admin_nama)
    .bind(&cfg.bootstrap_admin_kode_kantor)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    tracing::warn!("Admin awal dibuat dari env. Ganti password saat login pertama.");
    Ok(())
}
