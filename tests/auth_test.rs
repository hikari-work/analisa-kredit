//! Integration coverage for the auth module.
//!
//! Pure helpers (JWT, cookies, CSRF, hashing, policy, roles, office scope) get
//! direct calls. Route-level cases go through [`common::lazy_app`] only where
//! the request is rejected before any database access: unauthenticated 401,
//! extractor 422, CSRF/origin 403, and the forced-change guard 403.

// The frozen harness has one dead assignment; scope the allowance to the module.
#[allow(unused_assignments)]
mod common;

use std::collections::HashSet;

use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use http_body_util::BodyExt;
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};
use uuid::Uuid;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::auth::{self, ACCESS_TTL, AUD, AuthUser, Claims, ISS, UserSummary};

use common::{TEST_JWT_SECRET, json_request, lazy_app, lazy_state, send};

const USER_ID: &str = "11111111-1111-4111-8111-111111111111";
const KODE_KANTOR: &str = "1075";

fn summary(role: &str, kantor: &str, must_change_password: bool) -> UserSummary {
    UserSummary {
        id: Uuid::parse_str(USER_ID).expect("fixed uuid"),
        username: "deni_n".into(),
        nama: "Deni Contoh".into(),
        role: role.into(),
        kode_kantor: kantor.into(),
        kode_wilayah: None,
        must_change_password,
    }
}

fn auth_user(role: &str, kantor: &str) -> AuthUser {
    AuthUser {
        id: Uuid::parse_str(USER_ID).expect("fixed uuid"),
        username: "deni_n".into(),
        role: role.into(),
        kode_kantor: kantor.into(),
        kode_wilayah: None,
        must_change_password: false,
    }
}

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for &(name, value) in pairs {
        map.insert(
            HeaderName::from_bytes(name.as_bytes()).expect("header name"),
            HeaderValue::from_str(value).expect("header value"),
        );
    }
    map
}

fn parts_with(header_map: HeaderMap) -> axum::http::request::Parts {
    let mut req = Request::builder()
        .uri("/api/v1/auth/me")
        .body(Body::empty())
        .expect("request");
    *req.headers_mut() = header_map;
    req.into_parts().0
}

/// Deterministic claims. `exp` is supplied by the caller so no wall clock is
/// involved; `iat` trails it by exactly one access-token lifetime.
fn claims(exp: i64) -> Claims {
    Claims {
        iss: ISS.into(),
        aud: AUD.into(),
        sub: USER_ID.into(),
        role: "AO".into(),
        kode_kantor: KODE_KANTOR.into(),
        kode_wilayah: None,
        username: "deni_n".into(),
        must_change_password: false,
        jti: Uuid::parse_str(USER_ID).expect("fixed uuid").to_string(),
        iat: exp - ACCESS_TTL,
        exp,
    }
}

fn signed(claims: &Claims, secret: &[u8]) -> String {
    encode(
        &Header::new(Algorithm::HS256),
        claims,
        &EncodingKey::from_secret(secret),
    )
    .expect("sign token")
}

fn access_token(must_change_password: bool) -> String {
    auth::issue_access(
        TEST_JWT_SECRET,
        &summary("AO", KODE_KANTOR, must_change_password),
    )
    .expect("issue access token")
}

async fn extract(header_map: HeaderMap) -> Result<AuthUser, ApiError> {
    let state = lazy_state();
    let mut parts = parts_with(header_map);
    AuthUser::from_request_parts(&mut parts, &state).await
}

fn bearer_headers(token: &str) -> HeaderMap {
    headers(&[("authorization", &format!("Bearer {token}"))])
}

async fn response_json(response: Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).expect("ascii hex");
            u8::from_str_radix(text, 16).expect("hex pair")
        })
        .collect()
}

// JWT issuing and verification.

#[test]
fn issue_access_sets_documented_claims() {
    let source = summary("ANALIS", KODE_KANTOR, false);
    let token = auth::issue_access(TEST_JWT_SECRET, &source).expect("issue token");
    let decoded = auth::verify(&token, TEST_JWT_SECRET).expect("verify token");

    assert_eq!(decoded.iss, ISS);
    assert_eq!(decoded.aud, AUD);
    assert_eq!(decoded.sub, source.id.to_string());
    assert_eq!(decoded.role, "ANALIS");
    assert_eq!(decoded.kode_kantor, KODE_KANTOR);
    assert_eq!(decoded.kode_wilayah, None);
    assert_eq!(decoded.username, "deni_n");
    assert!(!decoded.must_change_password);
    assert_eq!(decoded.exp - decoded.iat, ACCESS_TTL);
    Uuid::parse_str(&decoded.jti).expect("jti is a uuid");
}

#[test]
fn verify_rejects_token_signed_with_another_secret() {
    let token = signed(&claims(2_000_000_000), TEST_JWT_SECRET);
    let error = auth::verify(&token, b"ffffffffffffffffffffffffffffffff")
        .expect_err("wrong secret must fail");
    assert!(matches!(error.kind(), ErrorKind::InvalidSignature));
}

#[test]
fn verify_rejects_expired_token() {
    let token = signed(&claims(1_700_000_000), TEST_JWT_SECRET);
    let error = auth::verify(&token, TEST_JWT_SECRET).expect_err("expired token must fail");
    assert!(matches!(error.kind(), ErrorKind::ExpiredSignature));
}

#[test]
fn verify_rejects_wrong_issuer() {
    let mut claim_set = claims(2_000_000_000);
    claim_set.iss = "someone-else".into();
    let token = signed(&claim_set, TEST_JWT_SECRET);
    let error = auth::verify(&token, TEST_JWT_SECRET).expect_err("wrong issuer must fail");
    assert!(matches!(error.kind(), ErrorKind::InvalidIssuer));
}

#[test]
fn verify_rejects_wrong_audience() {
    let mut claim_set = claims(2_000_000_000);
    claim_set.aud = "someone-else".into();
    let token = signed(&claim_set, TEST_JWT_SECRET);
    let error = auth::verify(&token, TEST_JWT_SECRET).expect_err("wrong audience must fail");
    assert!(matches!(error.kind(), ErrorKind::InvalidAudience));
}

#[test]
fn verify_rejects_malformed_token() {
    assert!(auth::verify("not-a-jwt", TEST_JWT_SECRET).is_err());
}

#[test]
fn bearer_extracts_only_the_bearer_scheme() {
    assert_eq!(
        auth::bearer(&headers(&[("authorization", "Bearer abc.def")])),
        Some("abc.def")
    );
    assert_eq!(
        auth::bearer(&headers(&[("authorization", "Basic abc")])),
        None
    );
    assert_eq!(
        auth::bearer(&headers(&[("authorization", "bearer abc")])),
        None
    );
    assert_eq!(auth::bearer(&HeaderMap::new()), None);
}

// AuthUser extractor.

#[tokio::test]
async fn extractor_rejects_missing_authorization_header() {
    let error = extract(HeaderMap::new()).await.expect_err("missing token");
    assert_eq!(error.code, Code::Unauthorized);
    assert_eq!(error.message, "Sesi tidak valid atau kedaluwarsa.");
}

#[tokio::test]
async fn extractor_rejects_non_bearer_scheme() {
    let error = extract(headers(&[("authorization", "Basic abc")]))
        .await
        .expect_err("wrong scheme");
    assert_eq!(error.code, Code::Unauthorized);
}

#[tokio::test]
async fn extractor_rejects_expired_token() {
    let token = signed(&claims(1_700_000_000), TEST_JWT_SECRET);
    let error = extract(bearer_headers(&token))
        .await
        .expect_err("expired token");
    assert_eq!(error.code, Code::Unauthorized);
}

#[tokio::test]
async fn extractor_rejects_token_with_non_uuid_subject() {
    let mut claim_set = claims(2_000_000_000);
    claim_set.sub = "bukan-uuid".into();
    let token = signed(&claim_set, TEST_JWT_SECRET);
    let error = extract(bearer_headers(&token))
        .await
        .expect_err("bad subject");
    assert_eq!(error.code, Code::Unauthorized);
}

#[tokio::test]
async fn extractor_builds_user_from_valid_token() {
    let token = access_token(true);
    let user = extract(bearer_headers(&token)).await.expect("valid token");
    assert_eq!(user.id, Uuid::parse_str(USER_ID).expect("uuid"));
    assert_eq!(user.username, "deni_n");
    assert_eq!(user.role, "AO");
    assert_eq!(user.kode_kantor, KODE_KANTOR);
    assert_eq!(user.kode_wilayah, None);
    assert!(user.must_change_password);
}

// Password hashing and policy.

#[test]
fn argon2_hash_round_trips_and_rejects_wrong_password() {
    let hash = auth::hash_password("Rahasia123").expect("hash password");
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "unexpected PHC prefix: {hash}"
    );
    assert!(auth::verify_password("Rahasia123", &hash));
    assert!(!auth::verify_password("Rahasia124", &hash));
}

#[test]
fn argon2_hashes_use_a_fresh_salt() {
    let first = auth::hash_password("Rahasia123").expect("first hash");
    let second = auth::hash_password("Rahasia123").expect("second hash");
    assert_ne!(first, second, "same password must not reuse a salt");
    assert!(auth::verify_password("Rahasia123", &first));
    assert!(auth::verify_password("Rahasia123", &second));
}

#[test]
fn verify_password_rejects_non_phc_input() {
    assert!(!auth::verify_password("Rahasia123", "not-a-phc"));
    assert!(!auth::verify_password("Rahasia123", ""));
}

#[test]
fn dummy_hash_is_a_valid_argon2_phc() {
    let parsed = argon2::password_hash::PasswordHash::new(auth::dummy_hash());
    assert!(
        parsed.is_ok(),
        "dummy hash must parse as an Argon2 PHC string"
    );
    assert!(!auth::verify_password("apa-saja", auth::dummy_hash()));
}

#[test]
fn password_policy_accepts_ten_and_128_character_passwords() {
    assert!(auth::check_password_policy("Abcdefg123", "deni_n").is_ok());
    let longest = "a1".repeat(64);
    assert_eq!(longest.len(), 128);
    assert!(auth::check_password_policy(&longest, "deni_n").is_ok());
}

#[test]
fn password_policy_rejects_short_and_overlong_passwords() {
    let short = auth::check_password_policy("Abcdefg12", "deni_n").expect_err("9 chars");
    assert_eq!(short.code, Code::Validation);
    assert_eq!(
        short.fields.as_ref().expect("fields")["password_baru"],
        json!("minimal 10 karakter")
    );

    let overlong = "a1".repeat(64) + "b";
    assert_eq!(overlong.len(), 129);
    let error = auth::check_password_policy(&overlong, "deni_n").expect_err("129 chars");
    assert_eq!(error.code, Code::Validation);
}

#[test]
fn password_policy_requires_a_letter_and_a_digit() {
    let letters_only = auth::check_password_policy("abcdefghij", "deni_n").expect_err("no digit");
    assert_eq!(
        letters_only.fields.as_ref().expect("fields")["password_baru"],
        json!("harus memuat huruf dan angka")
    );

    let digits_only = auth::check_password_policy("1234567890", "deni_n").expect_err("no letter");
    assert_eq!(digits_only.code, Code::Validation);
}

#[test]
fn password_policy_rejects_username_case_insensitively() {
    let error =
        auth::check_password_policy("ABCDEFGHIJ1", "abcdefghij1").expect_err("equals username");
    assert_eq!(error.code, Code::Validation);
    assert_eq!(
        error.fields.as_ref().expect("fields")["password_baru"],
        json!("tidak boleh sama dengan username")
    );
}

// Roles and office scoping.

#[test]
fn require_role_allows_admin_and_listed_role() {
    assert!(
        auth_user("AO", KODE_KANTOR)
            .require_role(&["AO", "ANALIS"])
            .is_ok()
    );
    assert!(
        auth_user("ADMIN", KODE_KANTOR)
            .require_role(&["AO"])
            .is_ok(),
        "ADMIN bypasses the role list"
    );
}

#[test]
fn require_role_rejects_unlisted_role() {
    let error = auth_user("AO", KODE_KANTOR)
        .require_role(&["KOMITE"])
        .expect_err("not allowed");
    assert_eq!(error.code, Code::Forbidden);
    assert_eq!(error.message, "Anda tidak berhak melakukan aksi ini.");
}

#[test]
fn require_role_exact_does_not_grant_admin_implicitly() {
    let error = auth_user("ADMIN", KODE_KANTOR)
        .require_role_exact(&["AO"])
        .expect_err("ADMIN is not in the exact list");
    assert_eq!(error.code, Code::Forbidden);
    assert!(
        auth_user("AO", KODE_KANTOR)
            .require_role_exact(&["AO"])
            .is_ok()
    );
}

#[test]
fn can_see_office_limits_regular_roles_to_their_own_office() {
    assert!(auth_user("AO", KODE_KANTOR).can_see_office(KODE_KANTOR));
    assert!(!auth_user("AO", KODE_KANTOR).can_see_office("1099"));
    assert!(!auth_user("KEPALA_CABANG", KODE_KANTOR).can_see_office("1099"));
    assert!(!auth_user("ANALIS", KODE_KANTOR).can_see_office("1099"));
}

#[test]
fn can_see_office_grants_cross_office_roles() {
    for role in [
        "ADMIN",
        "AUDITOR",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
        "KEPALA_WILAYAH",
    ] {
        assert!(
            auth_user(role, KODE_KANTOR).can_see_office("1099"),
            "{role} must see any office"
        );
    }
}

#[test]
fn is_auditor_only_for_auditor_role() {
    assert!(auth_user("AUDITOR", KODE_KANTOR).is_auditor());
    assert!(!auth_user("ADMIN", KODE_KANTOR).is_auditor());
}

// Refresh-token hashing, cookies, CSRF, and response shape.

#[test]
fn sha256_matches_known_digest() {
    assert_eq!(
        auth::sha256("abc"),
        hex_bytes("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_ne!(auth::sha256("abc"), auth::sha256("abd"));
}

#[test]
fn random_token_is_url_safe_and_unique() {
    let token = auth::random_token();
    assert_eq!(
        token.len(),
        43,
        "32 random bytes encode to 43 base64url chars"
    );
    assert!(
        token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        "token must be URL safe without padding: {token}"
    );
    let tokens: HashSet<String> = (0..64).map(|_| auth::random_token()).collect();
    assert_eq!(tokens.len(), 64, "random tokens must not repeat");
}

#[test]
fn cookie_reads_the_named_value_from_the_header() {
    let map = headers(&[("cookie", "a=1; bsy_rt=opaque-value; bsy_csrf=csrf-value")]);
    assert_eq!(auth::cookie(&map, "bsy_rt"), Some("opaque-value"));
    assert_eq!(auth::cookie(&map, "bsy_csrf"), Some("csrf-value"));
    assert_eq!(auth::cookie(&map, "missing"), None);
    assert_eq!(auth::cookie(&HeaderMap::new(), "bsy_rt"), None);
}

#[test]
fn set_cookie_marks_refresh_http_only_and_csrf_readable() {
    assert_eq!(
        auth::set_cookie("bsy_rt", "opaque", true, 43_200),
        "bsy_rt=opaque; Path=/api/v1/auth; Max-Age=43200; SameSite=Strict; Secure; HttpOnly"
    );
    assert_eq!(
        auth::set_cookie("bsy_csrf", "csrf", false, 43_200),
        "bsy_csrf=csrf; Path=/; Max-Age=43200; SameSite=Strict; Secure"
    );
}

#[test]
fn clear_cookie_expires_immediately() {
    assert_eq!(
        auth::clear_cookie("bsy_rt", true),
        "bsy_rt=; Path=/api/v1/auth; Max-Age=0; SameSite=Strict; Secure; HttpOnly"
    );
    assert_eq!(
        auth::clear_cookie("bsy_csrf", false),
        "bsy_csrf=; Path=/; Max-Age=0; SameSite=Strict; Secure"
    );
}

#[test]
fn attach_cookies_adds_both_set_cookie_headers() {
    let response = auth::attach_cookies(Response::new(Body::empty()), Some("rt"), Some("csrf"));
    let cookies: Vec<&str> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().expect("cookie header"))
        .collect();
    assert_eq!(cookies.len(), 2);
    assert!(cookies[0].starts_with("bsy_rt=rt; Path=/api/v1/auth;"));
    assert!(cookies[0].contains("HttpOnly"));
    assert!(cookies[1].starts_with("bsy_csrf=csrf; Path=/;"));
    assert!(!cookies[1].contains("HttpOnly"));
}

#[test]
fn clear_cookies_expires_both_headers() {
    let response = auth::clear_cookies(Response::new(Body::empty()));
    let cookies: Vec<&str> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().expect("cookie header"))
        .collect();
    assert_eq!(cookies.len(), 2);
    assert!(cookies.iter().all(|cookie| cookie.contains("Max-Age=0")));
}

#[tokio::test]
async fn login_response_carries_bearer_token_and_profile() {
    let source = summary("AO", KODE_KANTOR, true);
    let response = auth::login_response("jwt-token".into(), &source);
    let body = serde_json::to_value(response).expect("serialize login response");

    assert_eq!(body["access_token"], "jwt-token");
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["expires_in"], ACCESS_TTL);
    assert_eq!(body["pengguna"]["id"], USER_ID);
    assert_eq!(body["pengguna"]["username"], "deni_n");
    assert_eq!(body["pengguna"]["nama"], "Deni Contoh");
    assert_eq!(body["pengguna"]["role"], "AO");
    assert_eq!(body["pengguna"]["kode_kantor"], KODE_KANTOR);
    assert_eq!(body["pengguna"]["must_change_password"], true);
    assert!(
        body["pengguna"].get("kode_wilayah").is_none(),
        "login profile does not expose kode_wilayah"
    );
}

#[tokio::test]
async fn origin_ok_accepts_missing_or_allowed_origin() {
    let state = lazy_state();
    assert!(auth::origin_ok(&state, &HeaderMap::new()));
    assert!(auth::origin_ok(
        &state,
        &headers(&[("origin", "http://localhost")])
    ));
    assert!(auth::origin_ok(
        &state,
        &headers(&[("referer", "http://localhost/halaman/1")])
    ));
    assert!(auth::origin_ok(
        &state,
        &headers(&[("referer", "bukan-url")])
    ));
}

#[tokio::test]
async fn origin_ok_rejects_foreign_origin_and_prefers_it_over_referer() {
    let state = lazy_state();
    assert!(!auth::origin_ok(
        &state,
        &headers(&[("origin", "http://evil.test")])
    ));
    assert!(!auth::origin_ok(
        &state,
        &headers(&[("referer", "http://evil.test/halaman")])
    ));
    assert!(
        !auth::origin_ok(
            &state,
            &headers(&[
                ("origin", "http://evil.test"),
                ("referer", "http://localhost/halaman"),
            ])
        ),
        "Origin wins over Referer"
    );
}

#[test]
fn csrf_ok_requires_a_matching_non_empty_pair() {
    assert!(auth::csrf_ok(&headers(&[
        ("x-csrf-token", "token"),
        ("cookie", "bsy_csrf=token"),
    ])));
    assert!(!auth::csrf_ok(&headers(&[
        ("x-csrf-token", "token"),
        ("cookie", "bsy_csrf=other"),
    ])));
    assert!(!auth::csrf_ok(&headers(&[("x-csrf-token", "token")])));
    assert!(!auth::csrf_ok(&headers(&[("cookie", "bsy_csrf=token")])));
    assert!(!auth::csrf_ok(&headers(&[
        ("x-csrf-token", ""),
        ("cookie", "bsy_csrf="),
    ])));
}

#[test]
fn rate_key_uses_the_first_forwarded_ip_or_a_dash() {
    let forwarded = headers(&[("x-forwarded-for", "203.0.113.9, 10.0.0.1")]);
    assert_eq!(
        auth::rate_key("login", &forwarded, "deni_n"),
        "login:203.0.113.9:deni_n"
    );
    assert_eq!(
        auth::rate_key("login", &HeaderMap::new(), "deni_n"),
        "login:-:deni_n"
    );
}

// Auth errors mapped to HTTP.

#[tokio::test]
async fn auth_errors_map_to_http_status_and_json_body() {
    let forbidden = auth_user("AO", KODE_KANTOR)
        .require_role(&["KOMITE"])
        .expect_err("forbidden");
    let response = forbidden.into_response();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = response_json(response).await;
    assert_eq!(body["error"]["code"], "FORBIDDEN");
    assert_eq!(
        body["error"]["message"],
        "Anda tidak berhak melakukan aksi ini."
    );

    let invalid = auth::check_password_policy("pendek", "deni_n").expect_err("short");
    let response = invalid.into_response();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = response_json(response).await;
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(
        body["error"]["fields"]["password_baru"],
        "minimal 10 karakter"
    );

    let response = ApiError::unauthorized().into_response();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = response_json(response).await;
    assert_eq!(body["error"]["code"], "UNAUTHORIZED");
}

// Routes that reject before any database access.

#[tokio::test]
async fn auth_routes_reject_missing_token_before_db() {
    let app = lazy_app();

    let reply = send(
        &app,
        json_request(Method::GET, "/api/v1/auth/me", None, None, None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));

    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/change-password",
            Some(json!({"password_lama": "lama", "password_baru": "Rahasia123"})),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

#[tokio::test]
async fn login_rejects_invalid_input_before_db() {
    let app = lazy_app();

    for body in [
        json!({"username": "ab", "password": "x"}),
        json!({"username": "abc", "password": ""}),
        json!({"username": "a".repeat(33), "password": "x"}),
    ] {
        let reply = send(
            &app,
            json_request(
                Method::POST,
                "/api/v1/auth/login",
                Some(body.clone()),
                None,
                None,
            ),
        )
        .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "body {body}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "body {body}");
    }

    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/login",
            Some(json!({"username": "abc"})),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(
        reply.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "missing password field is a deserialization error"
    );
}

#[tokio::test]
async fn forgot_password_rejects_malformed_email_before_db() {
    let app = lazy_app();
    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/forgot-password",
            Some(json!({"email": "bukan-email"})),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(reply.body["error"]["fields"]["email"], "format salah");
}

#[tokio::test]
async fn reset_password_rejects_empty_token_before_db() {
    let app = lazy_app();
    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/reset-password",
            Some(json!({"token": "", "password_baru": "Rahasia123"})),
            None,
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

#[tokio::test]
async fn refresh_and_logout_require_csrf_before_db() {
    let app = lazy_app();

    let reply = send(
        &app,
        json_request(Method::POST, "/api/v1/auth/refresh", None, None, None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));

    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/refresh",
            None,
            None,
            Some("csrf"),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let reply = send(
        &app,
        json_request(Method::POST, "/api/v1/auth/logout", None, None, None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn refresh_without_refresh_cookie_is_unauthorized_before_db() {
    let app = lazy_app();
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/refresh")
        .header("x-csrf-token", "csrf")
        .header("cookie", "bsy_csrf=csrf")
        .body(Body::empty())
        .expect("request");
    let reply = send(&app, request).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

#[tokio::test]
async fn must_change_password_guard_blocks_business_routes() {
    let app = lazy_app();
    let token = access_token(true);
    let reply = send(
        &app,
        json_request(Method::GET, "/api/v1/debitur", None, Some(&token), None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
    assert_eq!(reply.body["error"]["message"], "Password wajib diganti.");
}

#[tokio::test]
async fn must_change_password_guard_still_allows_auth_paths() {
    let app = lazy_app();
    let token = access_token(true);

    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/logout",
            None,
            Some(&token),
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(
        reply.body["error"]["message"], "CSRF/Origin tidak valid.",
        "logout runs past the guard and fails on CSRF instead"
    );

    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/change-password",
            Some(json!({"password_lama": "lama", "password_baru": "pendek"})),
            Some(&token),
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
}

#[tokio::test]
async fn protected_route_rejects_garbage_and_expired_tokens() {
    let app = lazy_app();

    let reply = send(
        &app,
        json_request(
            Method::GET,
            "/api/v1/debitur",
            None,
            Some("not-a-jwt"),
            None,
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);

    let expired = signed(&claims(1_700_000_000), TEST_JWT_SECRET);
    let reply = send(
        &app,
        json_request(Method::GET, "/api/v1/debitur", None, Some(&expired), None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

#[tokio::test]
async fn change_password_rejects_incomplete_body_before_db() {
    let app = lazy_app();
    let token = access_token(false);
    let reply = send(
        &app,
        json_request(
            Method::POST,
            "/api/v1/auth/change-password",
            Some(json!({"password_lama": "Rahasia123"})),
            Some(&token),
            None,
        ),
    )
    .await;
    assert_eq!(
        reply.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "missing password_baru is a deserialization error"
    );
}
