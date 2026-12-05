//! Pengguna (user) administration: create a login together with its role.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::{AuthUser, ROLES, check_password_policy_for, hash_password};
use crate::shared::audit;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreatePenggunaRequest {
    pub username: String,
    pub password: String,
    pub nama: String,
    pub role: String,
    pub kode_kantor: String,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub kode_wilayah: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct PenggunaResponse {
    pub id: Uuid,
    pub username: String,
    pub nama: String,
    pub email: Option<String>,
    pub no_hp: Option<String>,
    pub role: String,
    pub kode_kantor: String,
    pub kode_wilayah: Option<String>,
    pub aktif: bool,
    pub must_change_password: bool,
    pub created_at: DateTime<Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/pengguna", post(create_pengguna))
}

pub async fn create_pengguna(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<CreatePenggunaRequest>,
) -> ApiResult<(StatusCode, Json<PenggunaResponse>)> {
    user.require_role_exact(&["ADMIN"])?;

    let username = validate_username(&body.username)?;
    check_password_policy_for("password", &body.password, &username)?;
    let nama = validate_nama(&body.nama)?;
    let role = validate_role(&body.role)?;
    let email = validate_email(body.email.as_deref())?;
    let no_hp = validate_no_hp(body.no_hp.as_deref())?;
    let kode_kantor = validate_kode_kantor(&body.kode_kantor)?;
    let kode_wilayah = validate_kode_wilayah(body.kode_wilayah.as_deref())?;
    if role == "KEPALA_WILAYAH" && kode_wilayah.is_none() {
        return Err(
            ApiError::validation("Kode wilayah wajib diisi untuk role KEPALA_WILAYAH.")
                .field("kode_wilayah", "wajib diisi"),
        );
    }

    let kantor: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM ref_kantor WHERE kode=$1")
        .bind(&kode_kantor)
        .fetch_optional(&st.pool)
        .await?;
    if kantor.is_none() {
        return Err(ApiError::not_found("Kantor tidak ditemukan."));
    }

    // Checked case-insensitively by CITEXT and without a deleted_at filter: the
    // unique index covers soft-deleted rows too.
    let taken: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM pengguna WHERE username=$1")
        .bind(&username)
        .fetch_optional(&st.pool)
        .await?;
    if taken.is_some() {
        return Err(
            ApiError::conflict("Username sudah dipakai.").field("username", "sudah dipakai")
        );
    }

    let hash = hash_password(&body.password)?;
    let mut tx = st.pool.begin().await?;
    let row = sqlx::query_as::<_, PenggunaResponse>(
        "INSERT INTO pengguna (username, password_hash, nama, email, no_hp, role, kode_kantor, kode_wilayah)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
         RETURNING id, username::text AS username, nama, email::text AS email, no_hp, role,
                   kode_kantor, kode_wilayah, aktif, must_change_password, created_at",
    )
    .bind(&username)
    .bind(&hash)
    .bind(&nama)
    .bind(&email)
    .bind(&no_hp)
    .bind(&role)
    .bind(&kode_kantor)
    .bind(&kode_wilayah)
    .fetch_one(&mut *tx)
    .await?;

    let id_string = row.id.to_string();
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "pengguna",
        Some(&id_string),
        Some(json!({
            "username": username,
            "nama": nama,
            "role": role,
            "kode_kantor": kode_kantor,
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(row)))
}

pub fn validate_username(raw: &str) -> ApiResult<String> {
    let username = raw.trim();
    let valid_len = (3..=32).contains(&username.chars().count());
    let valid_chars = username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if !valid_len || !valid_chars {
        return Err(ApiError::validation(
            "Username harus 3-32 karakter dan hanya boleh memuat huruf, angka, titik, garis bawah, atau tanda hubung.",
        )
        .field("username", "format tidak valid"));
    }
    Ok(username.to_string())
}

pub fn validate_nama(raw: &str) -> ApiResult<String> {
    let nama = raw.trim();
    let len = nama.chars().count();
    if len == 0 {
        return Err(ApiError::validation("Nama wajib diisi.").field("nama", "wajib diisi"));
    }
    if nama.chars().any(char::is_control) {
        return Err(ApiError::validation("Nama memuat karakter tidak valid.")
            .field("nama", "memuat karakter tidak valid"));
    }
    if len > 100 {
        return Err(ApiError::validation("Nama maksimal 100 karakter.")
            .field("nama", "maksimal 100 karakter"));
    }
    Ok(nama.to_string())
}

pub fn validate_role(raw: &str) -> ApiResult<String> {
    let role = raw.trim();
    if !ROLES.contains(&role) {
        return Err(ApiError::validation("Role tidak valid.").field("role", "role tidak dikenal"));
    }
    Ok(role.to_string())
}

pub fn validate_email(raw: Option<&str>) -> ApiResult<Option<String>> {
    let Some(raw) = raw else { return Ok(None) };
    let email = raw.trim();
    if email.is_empty() {
        return Ok(None);
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    let valid = parts.next().is_none()
        && !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && domain.split('.').all(|label| !label.is_empty())
        && !email.chars().any(char::is_whitespace)
        && !email.chars().any(char::is_control)
        && email.chars().count() <= 254;
    if !valid {
        return Err(
            ApiError::validation("Format email tidak valid.").field("email", "format tidak valid")
        );
    }
    Ok(Some(email.to_string()))
}

pub fn validate_no_hp(raw: Option<&str>) -> ApiResult<Option<String>> {
    let Some(raw) = raw else { return Ok(None) };
    let no_hp = raw.trim();
    if no_hp.is_empty() {
        return Ok(None);
    }
    let valid_len = (8..=15).contains(&no_hp.chars().count());
    let valid_chars = no_hp.chars().all(|c| c.is_ascii_digit() || c == '+');
    if !valid_len || !valid_chars {
        return Err(
            ApiError::validation("Nomor HP harus 8-15 karakter berupa angka atau '+'.")
                .field("no_hp", "format tidak valid"),
        );
    }
    Ok(Some(no_hp.to_string()))
}

pub fn validate_kode_kantor(raw: &str) -> ApiResult<String> {
    let kode = raw.trim();
    if kode.is_empty() {
        return Err(
            ApiError::validation("Kode kantor wajib diisi.").field("kode_kantor", "wajib diisi")
        );
    }
    if kode.chars().any(char::is_control) {
        return Err(
            ApiError::validation("Kode kantor memuat karakter tidak valid.")
                .field("kode_kantor", "memuat karakter tidak valid"),
        );
    }
    if kode.chars().count() > 10 {
        return Err(ApiError::validation("Kode kantor maksimal 10 karakter.")
            .field("kode_kantor", "maksimal 10 karakter"));
    }
    Ok(kode.to_string())
}

pub fn validate_kode_wilayah(raw: Option<&str>) -> ApiResult<Option<String>> {
    let Some(raw) = raw else { return Ok(None) };
    let kode = raw.trim();
    if kode.is_empty() {
        return Ok(None);
    }
    if kode.chars().any(char::is_control) {
        return Err(
            ApiError::validation("Kode wilayah memuat karakter tidak valid.")
                .field("kode_wilayah", "memuat karakter tidak valid"),
        );
    }
    if kode.chars().count() > 10 {
        return Err(ApiError::validation("Kode wilayah maksimal 10 karakter.")
            .field("kode_wilayah", "maksimal 10 karakter"));
    }
    Ok(Some(kode.to_string()))
}
