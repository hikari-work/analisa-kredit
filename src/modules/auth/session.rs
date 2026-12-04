//! Refresh-token cookies, CSRF double-submit, token hashing, login response shape.

use super::*;

pub(super) const RT_COOKIE: &str = "bsy_rt";
pub(super) const CSRF_COOKIE: &str = "bsy_csrf";
pub(super) const COOKIE_PATH: &str = "/api/v1/auth";

pub struct UserSummary {
    pub id: Uuid,
    pub username: String,
    pub nama: String,
    pub role: String,
    pub kode_kantor: String,
    pub kode_wilayah: Option<String>,
    pub must_change_password: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct UserRow {
    pub(super) id: Uuid,
    pub(super) username: String,
    pub(super) password_hash: String,
    pub(super) nama: String,
    pub(super) role: String,
    pub(super) kode_kantor: String,
    pub(super) kode_wilayah: Option<String>,
    pub(super) aktif: bool,
    pub(super) must_change_password: bool,
    pub(super) failed_attempts: i16,
    pub(super) locked_until: Option<chrono::DateTime<Utc>>,
}

impl UserRow {
    pub(super) fn summary(&self) -> UserSummary {
        UserSummary {
            id: self.id,
            username: self.username.clone(),
            nama: self.nama.clone(),
            role: self.role.clone(),
            kode_kantor: self.kode_kantor.clone(),
            kode_wilayah: self.kode_wilayah.clone(),
            must_change_password: self.must_change_password,
        }
    }
}

pub(super) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

pub(super) fn set_cookie(name: &str, value: &str, http_only: bool, max_age: i64) -> String {
    let path = if name == RT_COOKIE { COOKIE_PATH } else { "/" };
    format!(
        "{name}={value}; Path={path}; Max-Age={max_age}; SameSite=Strict; Secure{}",
        if http_only { "; HttpOnly" } else { "" }
    )
}

pub(super) fn clear_cookie(name: &str, http_only: bool) -> String {
    set_cookie(name, "", http_only, 0)
}

pub(super) fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(super) fn sha256(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub(super) fn origin_ok(st: &AppState, headers: &HeaderMap) -> bool {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let from_referer = || {
        headers
            .get(header::REFERER)
            .and_then(|v| v.to_str().ok())
            .and_then(|r| r.split_once("://"))
            .and_then(|(scheme, rest)| {
                rest.split('/')
                    .next()
                    .map(|host| format!("{scheme}://{host}"))
            })
    };
    match origin.map(|o| o.to_string()).or_else(from_referer) {
        None => true,
        Some(o) => st.cfg.app_origins.iter().any(|allowed| allowed == &o),
    }
}

pub(super) fn csrf_ok(headers: &HeaderMap) -> bool {
    match (
        headers.get("x-csrf-token").and_then(|v| v.to_str().ok()),
        cookie(headers, CSRF_COOKIE),
    ) {
        (Some(h), Some(c)) => !h.is_empty() && h == c,
        _ => false,
    }
}

pub(super) fn login_response(token: String, u: &UserSummary) -> LoginResponse {
    LoginResponse {
        access_token: token,
        token_type: "Bearer",
        expires_in: ACCESS_TTL,
        pengguna: UserResponse {
            id: u.id,
            username: u.username.clone(),
            nama: u.nama.clone(),
            role: u.role.clone(),
            kode_kantor: u.kode_kantor.clone(),
            must_change_password: u.must_change_password,
        },
    }
}

pub(super) fn attach_cookies(resp: Response, rt: Option<&str>, csrf: Option<&str>) -> Response {
    let mut resp = resp;
    if let Some(rt) = rt
        && let Ok(v) = HeaderValue::from_str(&set_cookie(RT_COOKIE, rt, true, REFRESH_TTL))
    {
        resp.headers_mut().append(header::SET_COOKIE, v);
    }
    if let Some(csrf) = csrf
        && let Ok(v) = HeaderValue::from_str(&set_cookie(CSRF_COOKIE, csrf, false, REFRESH_TTL))
    {
        resp.headers_mut().append(header::SET_COOKIE, v);
    }
    resp
}

pub(super) fn clear_cookies(resp: Response) -> Response {
    let mut resp = resp;
    for c in [
        clear_cookie(RT_COOKIE, true),
        clear_cookie(CSRF_COOKIE, false),
    ] {
        if let Ok(v) = HeaderValue::from_str(&c) {
            resp.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    resp
}

pub(super) fn rate_key(prefix: &str, headers: &HeaderMap, user: &str) -> String {
    format!(
        "{prefix}:{}:{user}",
        audit::client_ip(headers).unwrap_or_else(|| "-".into())
    )
}
