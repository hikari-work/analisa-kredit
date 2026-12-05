use axum::http::HeaderMap;
use serde_json::Value;
use sqlx::PgExecutor;
use std::net::IpAddr;
use uuid::Uuid;

#[allow(clippy::too_many_arguments)]
pub async fn log<'e, E>(
    ex: E,
    actor_id: Option<Uuid>,
    actor: &str,
    action: &str,
    entity: &str,
    entity_id: Option<&str>,
    changes: Option<Value>,
    ip: Option<&str>,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query(
        "INSERT INTO audit_log (aktor_id, aktor, aksi, entitas, entitas_id, perubahan, ip)
         VALUES ($1,$2,$3,$4,$5,$6,$7::inet)",
    )
    .bind(actor_id)
    .bind(actor)
    .bind(action)
    .bind(entity)
    .bind(entity_id)
    .bind(changes)
    .bind(ip)
    .execute(ex)
    .await?;
    Ok(())
}

pub fn client_ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<IpAddr>().ok())
        .map(|ip| ip.to_string())
}
