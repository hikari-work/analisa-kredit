//! End-to-end HTTP tests against the real dev Postgres.
//!
//! Each test drives the composed router (`create_app`) through HTTP and checks
//! the observable contract only: status, headers, JSON envelope, and money
//! values. When `DATABASE_URL` is unreachable the tests print a skip line and
//! return, so `cargo test` still passes on a bare checkout.
//!
//! Binary uploads (`POST /foto`, `POST /komite/{id}/berkas`, `GET /foto/{id}/file`)
//! need a live S3/MinIO bucket and are intentionally not exercised here.
//!
//! Isolation: every row is created under a `unique_suffix()`-derived username
//! or a 16-digit CIF derived from the process id and an atomic counter. Cleanup
//! deletes only rows owned by those users (explicit ids plus `created_by` /
//! `dibuat_oleh` on the dedicated test users), never seed or reference tables.

// The frozen harness carries one benign `unused_assignments` warning.
#[allow(unused_assignments)]
mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use analisa_kredit::create_app;
use analisa_kredit::modules::auth::hash_password;
use analisa_kredit::state::AppState;

use common::{Reply, db_state, json_request, send, unique_suffix};

/// Password shared by the temporary test users. It never leaves the test.
const TEST_PASSWORD: &str = "E2ePass12345";

macro_rules! ensure {
    ($cond:expr, $($arg:tt)*) => {
        if !$cond {
            return Err(format!($($arg)*));
        }
    };
}

/// Money/score comparison with an explicit tolerance, so the assertion is a
/// plain boolean rather than a negated float comparison.
fn approx(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() < tolerance
}

/// `db_state()` with the required skip message on a bare checkout.
async fn db_or_skip() -> Option<AppState> {
    let state = db_state().await;
    if state.is_none() {
        eprintln!("SKIP e2e: DATABASE_URL/Postgres not reachable");
    }
    state
}

/// A 16-digit CIF that cannot collide with seed data or a parallel test.
fn unique_cif() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!(
        "9900{:06}{:06}",
        std::process::id() % 1_000_000,
        n % 1_000_000
    )
}

fn ok(reply: Reply, want: StatusCode, what: &str) -> Result<Reply, String> {
    if reply.status == want {
        Ok(reply)
    } else {
        Err(format!(
            "{what}: expected {want}, got {} body={}",
            reply.status,
            reply.json()
        ))
    }
}

fn get_as(uri: &str, token: &str) -> Request<Body> {
    json_request(Method::GET, uri, None, Some(token), None)
}

async fn get_json(app: &Router, uri: &str, token: &str) -> Reply {
    send(app, get_as(uri, token)).await
}

async fn post_json_as(app: &Router, uri: &str, body: Value, token: &str) -> Reply {
    send(
        app,
        json_request(Method::POST, uri, Some(body), Some(token), None),
    )
    .await
}

async fn put_json_as(app: &Router, uri: &str, body: Value, token: &str) -> Reply {
    send(
        app,
        json_request(Method::PUT, uri, Some(body), Some(token), None),
    )
    .await
}

async fn patch_json_as(app: &Router, uri: &str, body: Value, token: &str) -> Reply {
    send(
        app,
        json_request(Method::PATCH, uri, Some(body), Some(token), None),
    )
    .await
}

fn set_cookie(reply: &Reply, name: &str) -> Option<String> {
    reply
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|value| {
            let text = value.to_str().ok()?;
            let pair = text.split(';').next()?;
            let (key, val) = pair.split_once('=')?;
            (key == name).then(|| val.to_string())
        })
}

/// Builds the refresh/logout request: the API reads the token from the cookie
/// and the CSRF secret from both the cookie and the `x-csrf-token` header.
fn cookie_request(
    uri: &str,
    refresh_token: &str,
    csrf: Option<&str>,
    origin: &str,
    csrf_header: Option<&str>,
) -> Request<Body> {
    let cookie = match csrf {
        Some(c) => format!("bsy_rt={refresh_token}; bsy_csrf={c}"),
        None => format!("bsy_rt={refresh_token}"),
    };
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::COOKIE, cookie)
        .header(header::ORIGIN, origin);
    if let Some(c) = csrf_header {
        builder = builder.header("x-csrf-token", c);
    }
    builder.body(Body::empty()).expect("request")
}

/// Test-owned users plus the ids needed to delete only this test's rows.
struct Harness {
    app: Router,
    pool: PgPool,
    office: String,
    origin: String,
    usernames: Vec<String>,
    user_ids: Vec<Uuid>,
    cifs: Vec<String>,
    credits: Vec<String>,
    agunans: Vec<String>,
}

impl Harness {
    /// Uses the configured admin office when it exists, otherwise any active
    /// office, so the same suite works on the dev DB and a freshly migrated one.
    async fn new(state: AppState) -> Self {
        let app = create_app(state.clone());
        let configured = state.cfg.bootstrap_admin_kode_kantor.clone();
        let configured_exists: Option<String> =
            sqlx::query_scalar("SELECT kode FROM ref_kantor WHERE kode=$1 AND aktif")
                .bind(&configured)
                .fetch_optional(&state.pool)
                .await
                .ok()
                .flatten();
        let office = match configured_exists {
            Some(code) => code,
            None => {
                sqlx::query_scalar("SELECT kode FROM ref_kantor WHERE aktif ORDER BY kode LIMIT 1")
                    .fetch_one(&state.pool)
                    .await
                    .unwrap_or(configured)
            }
        };
        let origin = state
            .cfg
            .app_origins
            .first()
            .cloned()
            .unwrap_or_else(|| "http://localhost".into());
        Self {
            app,
            pool: state.pool.clone(),
            office,
            origin,
            usernames: Vec::new(),
            user_ids: Vec::new(),
            cifs: Vec::new(),
            credits: Vec::new(),
            agunans: Vec::new(),
        }
    }

    fn login_request(&self, username: &str, password: &str) -> Request<Body> {
        json_request(
            Method::POST,
            "/api/v1/auth/login",
            Some(json!({"username": username, "password": password})),
            None,
            None,
        )
    }

    async fn login_reply(&self, username: &str, password: &str) -> Reply {
        send(&self.app, self.login_request(username, password)).await
    }

    async fn login(&self, username: &str, password: &str) -> Result<String, String> {
        let reply = ok(
            self.login_reply(username, password).await,
            StatusCode::OK,
            &format!("login {username}"),
        )?;
        reply
            .json()
            .get("access_token")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("login {username}: no access_token body={}", reply.json()))
    }

    /// Inserts a dedicated user and returns `(username, access_token)`.
    async fn add_user(&mut self, role: &str) -> Result<(String, String), String> {
        let username = format!("e2e{}", unique_suffix());
        let hash = hash_password(TEST_PASSWORD).map_err(|e| e.message.clone())?;
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO pengguna
                 (username, password_hash, nama, role, kode_kantor, must_change_password)
             VALUES ($1,$2,$3,$4,$5,false)
             ON CONFLICT (username) DO UPDATE SET
                 password_hash=EXCLUDED.password_hash,
                 nama=EXCLUDED.nama,
                 role=EXCLUDED.role,
                 kode_kantor=EXCLUDED.kode_kantor,
                 aktif=true,
                 must_change_password=false,
                 failed_attempts=0,
                 locked_until=NULL,
                 deleted_at=NULL
             RETURNING id",
        )
        .bind(&username)
        .bind(&hash)
        .bind(format!("E2E {role}"))
        .bind(role)
        .bind(&self.office)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("insert user {username}: {e}"))?;
        self.usernames.push(username.clone());
        self.user_ids.push(id);
        let token = self.login(&username, TEST_PASSWORD).await?;
        Ok((username, token))
    }

    fn track_cif(&mut self, cif: &str) {
        self.cifs.push(cif.to_string());
    }

    fn track_credit(&mut self, id: &str) {
        self.credits.push(id.to_string());
    }

    fn track_agunan(&mut self, id: &str) {
        self.agunans.push(id.to_string());
    }

    /// Deletes, in reverse FK order, only the rows this test created.
    async fn cleanup(&self) {
        let users = &self.user_ids;
        let usernames = &self.usernames;
        let cifs = &self.cifs;
        let credits = &self.credits;
        let agunans = &self.agunans;

        // Link rows first: agunan_kredit blocks both permohonan and agunan.
        del_text_uuid(
            &self.pool,
            "DELETE FROM agunan_kredit
              WHERE id_kredit = ANY($1::text[])
                 OR id_kredit IN (SELECT id_kredit FROM permohonan_kredit
                                   WHERE created_by = ANY($2::uuid[]))",
            credits,
            users,
        )
        .await;
        del_text_uuid(
            &self.pool,
            "DELETE FROM agunan
              WHERE id_agunan = ANY($1::text[]) OR created_by = ANY($2::uuid[])",
            agunans,
            users,
        )
        .await;
        // Cascades komite_*, deviasi, permohonan_penjamin and slik rows.
        del_text_uuid(
            &self.pool,
            "DELETE FROM permohonan_kredit
              WHERE id_kredit = ANY($1::text[]) OR created_by = ANY($2::uuid[])",
            credits,
            users,
        )
        .await;
        del_text_uuid(
            &self.pool,
            "DELETE FROM analisa_5c
              WHERE cif::text = ANY($1::text[]) OR created_by = ANY($2::uuid[])",
            cifs,
            users,
        )
        .await;
        // Cascades neraca, laba_rugi, items and repayment_capacity.
        del_text_uuid(
            &self.pool,
            "DELETE FROM analisa_keuangan
              WHERE cif::text = ANY($1::text[]) OR created_by = ANY($2::uuid[])",
            cifs,
            users,
        )
        .await;
        del_text_text(
            &self.pool,
            "DELETE FROM slik
              WHERE cif::text = ANY($1::text[]) OR id_kredit = ANY($2::text[])",
            cifs,
            credits,
        )
        .await;
        del_uuid(
            &self.pool,
            "DELETE FROM simulasi WHERE dibuat_oleh = ANY($1::uuid[])",
            users,
        )
        .await;
        del_text(
            &self.pool,
            "DELETE FROM debitur WHERE cif::text = ANY($1::text[])",
            cifs,
        )
        .await;
        del_uuid(
            &self.pool,
            "DELETE FROM refresh_token WHERE pengguna_id = ANY($1::uuid[])",
            users,
        )
        .await;
        del_text(
            &self.pool,
            "DELETE FROM audit_log WHERE aktor = ANY($1::text[])",
            usernames,
        )
        .await;
        del_uuid(
            &self.pool,
            "DELETE FROM pengguna WHERE id = ANY($1::uuid[])",
            users,
        )
        .await;
    }
}

async fn del_text(pool: &PgPool, sql: &str, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    if let Err(e) = sqlx::query(sql).bind(ids.to_vec()).execute(pool).await {
        eprintln!("cleanup: {sql}: {e}");
    }
}

async fn del_uuid(pool: &PgPool, sql: &str, ids: &[Uuid]) {
    if ids.is_empty() {
        return;
    }
    if let Err(e) = sqlx::query(sql).bind(ids.to_vec()).execute(pool).await {
        eprintln!("cleanup: {sql}: {e}");
    }
}

async fn del_text_text(pool: &PgPool, sql: &str, a: &[String], b: &[String]) {
    if a.is_empty() && b.is_empty() {
        return;
    }
    if let Err(e) = sqlx::query(sql)
        .bind(a.to_vec())
        .bind(b.to_vec())
        .execute(pool)
        .await
    {
        eprintln!("cleanup: {sql}: {e}");
    }
}

async fn del_text_uuid(pool: &PgPool, sql: &str, a: &[String], b: &[Uuid]) {
    if a.is_empty() && b.is_empty() {
        return;
    }
    if let Err(e) = sqlx::query(sql)
        .bind(a.to_vec())
        .bind(b.to_vec())
        .execute(pool)
        .await
    {
        eprintln!("cleanup: {sql}: {e}");
    }
}

fn debtor_body(
    cif: &str,
    nama_sesuai_id: &str,
    nama_lengkap: &str,
    nama_panggilan: &str,
    jenis_kelamin: &str,
    tanggal_lahir: &str,
) -> Value {
    json!({
        "cif": cif,
        "nama_sesuai_id": nama_sesuai_id,
        "nama_lengkap": nama_lengkap,
        "nama_panggilan": nama_panggilan,
        "jenis_id": "1",
        "jenis_kelamin": jenis_kelamin,
        "tempat_lahir": "Purbalingga",
        "tanggal_lahir": tanggal_lahir,
        "status_perkawinan": "2",
        "agama": "1",
        "pendidikan": "4",
        "hobi": "Membaca",
        "hubungan_dengan_bank": "0001",
        "golongan_debitur": "0148",
        "rt": "003",
        "rw": "016",
        "kode_provinsi": "33",
        "kode_kabupaten": "33.03",
        "kode_kecamatan": "33.03.16",
        "kode_desa": "33.03.16.2004",
        "tahun_tinggal": 10,
        "status_tempat_tinggal": "2",
        "nama_ibu_kandung": "SITI",
        "kode_sektor_ekonomi": "01469",
        "pekerjaan": "013",
        "detail_pekerjaan": "Pedagang",
        "lama_bekerja_tahun": 5,
        "tempat_bekerja": "Pasar",
        "alamat_tempat_bekerja": "Pasar",
        "sumber_penghasilan": "22",
        "pisah_harta": "n"
    })
}

fn permohonan_body(cif: &str, ao: &str) -> Value {
    json!({
        "id_debitur": cif,
        "status_pinjaman": 1,
        "kredit_ke": 1,
        "fasilitas_ke": 1,
        "sistem_angsuran": "flat",
        "nominal_ajuan": 550_000_000,
        "tipe_kredit": 1,
        "jenis_penggunaan": 10,
        "tujuan_penggunaan": "Modal kerja",
        "plafon": 550_000_000,
        "jangka_waktu": 24,
        "suku_bunga": 9,
        "provisi": 0.75,
        "biaya_administrasi": 0,
        "ao": ao,
        "angsuran_via": 1,
        "asuransi_jiwa": 0,
        "kewenangan": 10
    })
}

fn f64_field(reply: &Reply, key: &str) -> Result<f64, String> {
    reply
        .json()
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("missing numeric field {key} in body={}", reply.json()))
}

fn str_field<'a>(reply: &'a Reply, key: &str) -> Result<&'a str, String> {
    reply
        .json()
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string field {key} in body={}", reply.json()))
}

fn assert_pdf(reply: &Reply, what: &str) -> Result<(), String> {
    ensure!(
        reply
            .header("content-type")
            .is_some_and(|v| v.starts_with("application/pdf")),
        "{what}: expected application/pdf, got {:?}",
        reply.header("content-type")
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Auth: login, me, refresh rotation/reuse, CSRF, logout.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auth_login_me_refresh_csrf_and_logout() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_auth(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("auth_login_me_refresh_csrf_and_logout: {e}");
    }
}

async fn run_auth(h: &mut Harness) -> Result<(), String> {
    let (username, token) = h.add_user("AO").await?;

    // Login response shape and cookie issuance.
    let login = ok(
        h.login_reply(&username, TEST_PASSWORD).await,
        StatusCode::OK,
        "login",
    )?;
    ensure!(
        login.json()["token_type"] == "Bearer",
        "token_type: {}",
        login.json()
    );
    ensure!(
        login.json()["expires_in"].as_i64() == Some(300),
        "expires_in: {}",
        login.json()
    );
    ensure!(
        login.json()["pengguna"]["role"] == "AO",
        "role: {}",
        login.json()
    );
    ensure!(
        login.json()["pengguna"]["kode_kantor"] == h.office.as_str(),
        "kode_kantor: {}",
        login.json()
    );
    ensure!(
        login.json()["pengguna"]["must_change_password"] == false,
        "must_change_password: {}",
        login.json()
    );
    let token1 = str_field(&login, "access_token")?.to_string();
    let rt1 = set_cookie(&login, "bsy_rt").ok_or("login: bsy_rt cookie missing")?;
    let csrf1 = set_cookie(&login, "bsy_csrf").ok_or("login: bsy_csrf cookie missing")?;

    // Authenticated /me and the unauthenticated rejection.
    let me = ok(
        get_json(&h.app, "/api/v1/auth/me", &token1).await,
        StatusCode::OK,
        "me",
    )?;
    ensure!(
        me.json()["username"].as_str() == Some(username.as_str()),
        "me username: {}",
        me.json()
    );
    ensure!(me.json()["role"] == "AO", "me role: {}", me.json());
    let unauth = get_json(&h.app, "/api/v1/auth/me", "").await;
    ensure!(
        unauth.status == StatusCode::UNAUTHORIZED,
        "me without token: {} {}",
        unauth.status,
        unauth.json()
    );
    ensure!(
        unauth.error_code() == Some("UNAUTHORIZED"),
        "me without token error code: {}",
        unauth.json()
    );

    // Wrong password.
    let bad = ok(
        h.login_reply(&username, "salah-sekali").await,
        StatusCode::UNAUTHORIZED,
        "wrong password",
    )?;
    ensure!(
        bad.error_code() == Some("UNAUTHORIZED"),
        "wrong password error code: {}",
        bad.json()
    );

    // Refresh rotates the token.
    let rotated = ok(
        send(
            &h.app,
            cookie_request(
                "/api/v1/auth/refresh",
                &rt1,
                Some(&csrf1),
                &h.origin,
                Some(&csrf1),
            ),
        )
        .await,
        StatusCode::OK,
        "refresh",
    )?;
    let rt2 = set_cookie(&rotated, "bsy_rt").ok_or("refresh: bsy_rt cookie missing")?;
    let csrf2 = set_cookie(&rotated, "bsy_csrf").ok_or("refresh: bsy_csrf cookie missing")?;
    ensure!(rt2 != rt1, "refresh did not rotate bsy_rt");
    ensure!(
        rotated.json()["access_token"].as_str().is_some(),
        "refresh access_token: {}",
        rotated.json()
    );

    // CSRF double-submit failures are rejected before the token is claimed.
    let no_csrf = send(
        &h.app,
        cookie_request("/api/v1/auth/refresh", &rt2, Some(&csrf2), &h.origin, None),
    )
    .await;
    ensure!(
        no_csrf.status == StatusCode::FORBIDDEN,
        "refresh without x-csrf-token: {} {}",
        no_csrf.status,
        no_csrf.json()
    );
    let wrong_csrf = send(
        &h.app,
        cookie_request(
            "/api/v1/auth/refresh",
            &rt2,
            Some(&csrf2),
            &h.origin,
            Some("wrong-token"),
        ),
    )
    .await;
    ensure!(
        wrong_csrf.status == StatusCode::FORBIDDEN,
        "refresh with wrong x-csrf-token: {} {}",
        wrong_csrf.status,
        wrong_csrf.json()
    );

    // Second rotation succeeds and yields a third token.
    let rotated2 = ok(
        send(
            &h.app,
            cookie_request(
                "/api/v1/auth/refresh",
                &rt2,
                Some(&csrf2),
                &h.origin,
                Some(&csrf2),
            ),
        )
        .await,
        StatusCode::OK,
        "refresh #2",
    )?;
    let rt3 = set_cookie(&rotated2, "bsy_rt").ok_or("refresh #2: bsy_rt cookie missing")?;
    let csrf3 = set_cookie(&rotated2, "bsy_csrf").ok_or("refresh #2: bsy_csrf cookie missing")?;
    ensure!(rt3 != rt2, "refresh #2 did not rotate bsy_rt");

    // Reusing an already-rotated refresh token is rejected.
    let reuse = send(
        &h.app,
        cookie_request(
            "/api/v1/auth/refresh",
            &rt1,
            Some(&csrf3),
            &h.origin,
            Some(&csrf3),
        ),
    )
    .await;
    ensure!(
        reuse.status == StatusCode::UNAUTHORIZED,
        "refresh reuse: {} {}",
        reuse.status,
        reuse.json()
    );

    // Fresh login, then logout clears the session and revokes its token.
    let login2 = ok(
        h.login_reply(&username, TEST_PASSWORD).await,
        StatusCode::OK,
        "login #2",
    )?;
    let rt4 = set_cookie(&login2, "bsy_rt").ok_or("login #2: bsy_rt cookie missing")?;
    let csrf4 = set_cookie(&login2, "bsy_csrf").ok_or("login #2: bsy_csrf cookie missing")?;
    let no_csrf_logout = send(
        &h.app,
        cookie_request("/api/v1/auth/logout", &rt4, Some(&csrf4), &h.origin, None),
    )
    .await;
    ensure!(
        no_csrf_logout.status == StatusCode::FORBIDDEN,
        "logout without csrf: {} {}",
        no_csrf_logout.status,
        no_csrf_logout.json()
    );
    let logout = ok(
        send(
            &h.app,
            cookie_request(
                "/api/v1/auth/logout",
                &rt4,
                Some(&csrf4),
                &h.origin,
                Some(&csrf4),
            ),
        )
        .await,
        StatusCode::NO_CONTENT,
        "logout",
    )?;
    ensure!(
        logout.headers.contains_key(header::SET_COOKIE),
        "logout should clear cookies"
    );
    let after_logout = send(
        &h.app,
        cookie_request(
            "/api/v1/auth/refresh",
            &rt4,
            Some(&csrf4),
            &h.origin,
            Some(&csrf4),
        ),
    )
    .await;
    ensure!(
        after_logout.status == StatusCode::UNAUTHORIZED,
        "refresh after logout: {} {}",
        after_logout.status,
        after_logout.json()
    );

    // The token minted by the first add_user/login flow is still valid.
    let me_again = ok(
        get_json(&h.app, "/api/v1/auth/me", &token).await,
        StatusCode::OK,
        "me with original token",
    )?;
    ensure!(
        me_again.json()["role"] == "AO",
        "me original token: {}",
        me_again.json()
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Role and office enforcement.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn role_and_office_are_enforced() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_role_checks(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("role_and_office_are_enforced: {e}");
    }
}

async fn run_role_checks(h: &mut Harness) -> Result<(), String> {
    let (ao_user, ao) = h.add_user("AO").await?;
    let (_analis_user, analis) = h.add_user("ANALIS").await?;

    // Admin/AUDITOR-only audit log: a low-privilege AO is denied.
    let audit = get_json(&h.app, "/api/v1/audit", &ao).await;
    ensure!(
        audit.status == StatusCode::FORBIDDEN,
        "AO audit: {} {}",
        audit.status,
        audit.json()
    );
    ensure!(
        audit.error_code() == Some("FORBIDDEN"),
        "AO audit error code: {}",
        audit.json()
    );

    // ANALIS may not create a debitur (ADMIN/AO only).
    let create = post_json_as(
        &h.app,
        "/api/v1/debitur",
        json!({"cif": unique_cif()}),
        &analis,
    )
    .await;
    ensure!(
        create.status == StatusCode::FORBIDDEN,
        "ANALIS create debitur: {} {}",
        create.status,
        create.json()
    );

    // Office scoping: an AO cannot create a permohonan outside its office.
    let mut body = permohonan_body("3303160707740009", &ao_user);
    body["kode_kantor"] = json!("9999");
    let scoped = post_json_as(&h.app, "/api/v1/permohonan", body, &ao).await;
    ensure!(
        scoped.status == StatusCode::FORBIDDEN,
        "AO out-of-office permohonan: {} {}",
        scoped.status,
        scoped.json()
    );
    ensure!(
        scoped.error_code() == Some("FORBIDDEN"),
        "out-of-office error code: {}",
        scoped.json()
    );

    // The AO token itself is valid.
    let me = ok(
        get_json(&h.app, "/api/v1/auth/me", &ao).await,
        StatusCode::OK,
        "AO me",
    )?;
    ensure!(me.json()["role"] == "AO", "AO me: {}", me.json());
    Ok(())
}

// ---------------------------------------------------------------------------
// Cross-module lifecycle.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn cross_module_credit_lifecycle() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_lifecycle(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cross_module_credit_lifecycle: {e}");
    }
}

async fn run_lifecycle(h: &mut Harness) -> Result<(), String> {
    let (ao_user, ao) = h.add_user("AO").await?;
    let (_analis_user, analis) = h.add_user("ANALIS").await?;
    let (_kacab_user, kacab) = h.add_user("KEPALA_CABANG").await?;

    let cif_main = unique_cif();
    let cif_guarantor = unique_cif();
    h.track_cif(&cif_main);
    h.track_cif(&cif_guarantor);

    // Debitur: create, detail, list.
    let created = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &cif_main,
                "BUDI SANTOSO",
                "Budi Santoso",
                "Budi",
                "l",
                "1985-04-12",
            ),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debitur",
    )?;
    ensure!(
        created.json()["cif"].as_str() == Some(cif_main.as_str()),
        "create debitur cif: {}",
        created.json()
    );
    ensure!(
        created.json()["umur"].as_i64().unwrap_or(0) > 0,
        "create debitur umur: {}",
        created.json()
    );

    let guarantor = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &cif_guarantor,
                "SITI AMINAH",
                "Siti Aminah",
                "Siti",
                "p",
                "1987-02-03",
            ),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debitur penjamin",
    )?;
    ensure!(
        guarantor.json()["cif"].as_str() == Some(cif_guarantor.as_str()),
        "guarantor cif: {}",
        guarantor.json()
    );

    let detail = ok(
        get_json(&h.app, &format!("/api/v1/debitur/{cif_main}"), &ao).await,
        StatusCode::OK,
        "debitur detail",
    )?;
    ensure!(
        detail.json()["cif"].as_str() == Some(cif_main.as_str()),
        "debitur detail cif: {}",
        detail.json()
    );

    let listed = ok(
        get_json(&h.app, &format!("/api/v1/debitur?q={cif_main}"), &ao).await,
        StatusCode::OK,
        "debitur list",
    )?;
    let items = listed.json()["items"]
        .as_array()
        .ok_or_else(|| format!("debitur list items: {}", listed.json()))?;
    ensure!(
        items
            .iter()
            .any(|i| i["cif"].as_str() == Some(cif_main.as_str())),
        "debitur list does not contain {cif_main}: {}",
        listed.json()
    );

    // Permohonan kredit: create, detail, list.
    let permohonan = ok(
        post_json_as(
            &h.app,
            "/api/v1/permohonan",
            permohonan_body(&cif_main, &ao_user),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create permohonan",
    )?;
    let credit_id = str_field(&permohonan, "id_kredit")?.to_string();
    h.track_credit(&credit_id);
    ensure!(
        credit_id.len() == 18 && credit_id.bytes().all(|b| b.is_ascii_digit()),
        "id_kredit shape: {credit_id}"
    );
    ensure!(
        permohonan.json()["status"] == "DRAFT",
        "permohonan status: {}",
        permohonan.json()
    );
    let provision = f64_field(&permohonan, "nominal_provisi")?;
    ensure!(
        approx(provision, 4_125_000.0, 0.01),
        "nominal_provisi: {provision}"
    );
    let installment = f64_field(&permohonan, "jumlah_angsuran")?;
    ensure!(
        approx(installment, 27_041_700.0, 1.0),
        "jumlah_angsuran: {installment}"
    );

    let permohonan_detail = ok(
        get_json(&h.app, &format!("/api/v1/permohonan/{credit_id}"), &ao).await,
        StatusCode::OK,
        "permohonan detail",
    )?;
    ensure!(
        permohonan_detail.json()["id_kredit"].as_str() == Some(credit_id.as_str()),
        "permohonan detail: {}",
        permohonan_detail.json()
    );

    let permohonan_list = ok(
        get_json(&h.app, &format!("/api/v1/permohonan?q={credit_id}"), &ao).await,
        StatusCode::OK,
        "permohonan list",
    )?;
    let rows = permohonan_list.json()["items"]
        .as_array()
        .ok_or_else(|| format!("permohonan list items: {}", permohonan_list.json()))?;
    ensure!(
        rows.iter()
            .any(|r| r["id_kredit"].as_str() == Some(credit_id.as_str())),
        "permohonan list does not contain {credit_id}: {}",
        permohonan_list.json()
    );

    // Deviasi (PRM-9), still on a DRAFT credit.
    let deviation = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/deviasi"),
            json!({
                "penyimpangan": "LTV lebih dari 75%",
                "ketentuan": "Maks 75%",
                "dasar_pertimbangan": "Agunan mencukupi"
            }),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create deviasi",
    )?;
    ensure!(
        deviation.json()["id_kredit"].as_str() == Some(credit_id.as_str()),
        "deviasi: {}",
        deviation.json()
    );
    let deviations = ok(
        get_json(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/deviasi"),
            &ao,
        )
        .await,
        StatusCode::OK,
        "list deviasi",
    )?;
    ensure!(
        deviations.json().as_array().is_some_and(|a| !a.is_empty()),
        "deviasi list: {}",
        deviations.json()
    );

    // Agunan: create (links to the credit and the guarantor debitur), list, detail.
    let agunan = ok(
        post_json_as(
            &h.app,
            "/api/v1/agunan",
            json!({
                "id_kredit": credit_id,
                "kode_jenis": "602",
                "detail": {
                    "nomor_sertifikat": "M-123",
                    "luas_tanah": 120,
                    "atas_nama": "BUDI",
                    "nilai_pasar_tanah": 552_500_000,
                    "ada_bangunan": true,
                    "luas_bangunan": 80,
                    "nilai_pasar_bangunan": 0
                },
                "relasi": {
                    "nilai_diagunkan": 442_000_000,
                    "pengikatan": "01",
                    "peringkat": 1,
                    "nilai_pengikatan": 550_000_000,
                    "notaris": "Notaris A",
                    "id_penjamin": cif_guarantor
                }
            }),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create agunan",
    )?;
    let agunan_id = str_field(&agunan, "id_agunan")?.to_string();
    h.track_agunan(&agunan_id);
    ensure!(
        agunan_id.starts_with(&format!("AGN-{credit_id}-")),
        "id_agunan: {agunan_id}"
    );
    let market = f64_field(&agunan, "nilai_pasar")?;
    ensure!(approx(market, 552_500_000.0, 0.01), "nilai_pasar: {market}");
    let bank = f64_field(&agunan, "nilai_bank")?;
    ensure!(approx(bank, 442_000_000.0, 0.01), "nilai_bank: {bank}");

    let agunan_list = ok(
        get_json(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/agunan"),
            &ao,
        )
        .await,
        StatusCode::OK,
        "list agunan",
    )?;
    ensure!(
        agunan_list.json()["total"].as_i64() == Some(1),
        "agunan total: {}",
        agunan_list.json()
    );
    let agunan_detail = ok(
        get_json(&h.app, &format!("/api/v1/agunan/{agunan_id}"), &ao).await,
        StatusCode::OK,
        "agunan detail",
    )?;
    ensure!(
        agunan_detail.json()["id_agunan"].as_str() == Some(agunan_id.as_str()),
        "agunan detail: {}",
        agunan_detail.json()
    );

    // Analisa keuangan: create, neraca, laba rugi + item, repayment capacity.
    let analisa = ok(
        post_json_as(
            &h.app,
            "/api/v1/analisa-keuangan",
            json!({
                "id_debitur": cif_main,
                "jenis_repayment": "1",
                "periode_laporan": "1",
                "id_kredit": credit_id,
                "tahun": 2026
            }),
            &analis,
        )
        .await,
        StatusCode::CREATED,
        "create analisa keuangan",
    )?;
    let analisa_id = analisa.json()["id"]
        .as_i64()
        .ok_or_else(|| format!("analisa id: {}", analisa.json()))?;

    let neraca = ok(
        put_json_as(
            &h.app,
            &format!("/api/v1/analisa-keuangan/{analisa_id}/neraca"),
            json!({
                "aktiva_kas": 1_000_000,
                "aktiva_simpanan_di_bank": 5_000_000,
                "aktiva_piutang": 2_000_000,
                "aktiva_persediaan": 3_000_000,
                "aktiva_lainnya": 0,
                "aktiva_aset_tetap": 10_000_000,
                "aktiva_aset_tetap_penyusutan": 1_000_000,
                "pasiva_hutang_usaha": 2_000_000,
                "pasiva_hutang_bank": 5_000_000,
                "pasiva_modal": 13_000_000,
                "pasiva_rugi_laba_tahun_sebelumnya": 0
            }),
            &analis,
        )
        .await,
        StatusCode::OK,
        "put neraca",
    )?;
    let selisih = f64_field(&neraca, "selisih")?;
    ensure!(approx(selisih, 0.0, 0.01), "neraca selisih: {selisih}");

    ok(
        put_json_as(
            &h.app,
            &format!("/api/v1/analisa-keuangan/{analisa_id}/laba-rugi"),
            json!({"pajak": 1_000_000}),
            &analis,
        )
        .await,
        StatusCode::OK,
        "put laba rugi",
    )?;

    let item = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/analisa-keuangan/{analisa_id}/laba-rugi/item"),
            json!({
                "jenis": "PENDAPATAN",
                "kelompok": "USAHA",
                "coa1": "4101",
                "keterangan": "Penjualan",
                "nominal": 60_000_000
            }),
            &analis,
        )
        .await,
        StatusCode::CREATED,
        "create laba rugi item",
    )?;
    ensure!(
        item.json()["id"].as_i64().is_some(),
        "laba rugi item: {}",
        item.json()
    );

    let capacity = ok(
        get_json(
            &h.app,
            &format!(
                "/api/v1/analisa-keuangan/{analisa_id}/repayment-capacity?angsuran_bulanan=27041700"
            ),
            &analis,
        )
        .await,
        StatusCode::OK,
        "repayment capacity",
    )?;
    let laba_bersih = f64_field(&capacity, "laba_bersih")?;
    ensure!(
        approx(laba_bersih, 59_000_000.0, 0.01),
        "capacity laba_bersih: {laba_bersih}"
    );
    ensure!(
        capacity.json()["status"] == "TIDAK_MEMADAI",
        "capacity status: {}",
        capacity.json()
    );

    // Analisa 5C: upsert, read, history.
    let five_c = ok(
        put_json_as(
            &h.app,
            &format!("/api/v1/analisa-5c/{cif_main}"),
            json!({
                "id_kredit": credit_id,
                "profile": "Usaha dagang",
                "watak": "Baik",
                "kemampuan": "Cukup",
                "modal": "Memadai",
                "agunan": "Cukup",
                "kondisi_keuangan": "Stabil",
                "skor_watak": 4,
                "skor_kemampuan": 4,
                "skor_modal": 3,
                "skor_agunan": 4,
                "skor_kondisi": 3,
                "rekomendasi": "LAYAK"
            }),
            &analis,
        )
        .await,
        StatusCode::OK,
        "put analisa 5c",
    )?;
    let total_score = f64_field(&five_c, "skor_total")?;
    ensure!(
        approx(total_score, 3.75, 0.001),
        "skor_total: {total_score}"
    );
    ok(
        get_json(&h.app, &format!("/api/v1/analisa-5c/{cif_main}"), &ao).await,
        StatusCode::OK,
        "get analisa 5c",
    )?;
    let history = ok(
        get_json(
            &h.app,
            &format!("/api/v1/analisa-5c/{cif_main}/histori"),
            &ao,
        )
        .await,
        StatusCode::OK,
        "analisa 5c history",
    )?;
    ensure!(
        history.json()["items"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "5c history: {}",
        history.json()
    );

    // SLIK: create, list, summary.
    let slik = ok(
        post_json_as(
            &h.app,
            "/api/v1/slik",
            json!({
                "id_kredit": credit_id,
                "status_milik": "DEBITUR",
                "nama_pemilik": "BUDI SANTOSO",
                "kode_ljk": "002",
                "nomor_pinjaman": "PL-1",
                "sistem_angsuran": "FLAT",
                "jangka_waktu": 12,
                "kualitas": "LANCAR",
                "jenis_penggunaan": "MODAL_KERJA",
                "plafon": 5_000_000,
                "bakidebet": 4_931_088,
                "tunggakan_bunga": 0,
                "tunggakan_pokok": 0,
                "total_angsuran": 450_000,
                "status_permohonan": "TETAP_JALAN",
                "digabung": false
            }),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create slik",
    )?;
    ensure!(
        slik.json()["cif"].as_str() == Some(cif_main.as_str()),
        "slik cif: {}",
        slik.json()
    );
    let slik_list = ok(
        get_json(&h.app, &format!("/api/v1/slik?id_kredit={credit_id}"), &ao).await,
        StatusCode::OK,
        "list slik",
    )?;
    ensure!(
        slik_list.json()["items"]
            .as_array()
            .is_some_and(|a| a.len() == 1),
        "slik list: {}",
        slik_list.json()
    );
    let summary = ok(
        get_json(
            &h.app,
            &format!("/api/v1/slik/ringkasan?id_kredit={credit_id}"),
            &ao,
        )
        .await,
        StatusCode::OK,
        "slik summary",
    )?;
    let baki = f64_field(&summary, "total_bakidebet")?;
    ensure!(approx(baki, 4_931_088.0, 0.01), "total_bakidebet: {baki}");

    // Sandi kredit: upsert, read, reference lists.
    let sandi = ok(
        put_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/sandi-kredit"),
            json!({
                "kategori_debitur": "1",
                "jenis_kredit": "1",
                "sifat_kredit": "1",
                "jenis_penggunaan": "10",
                "orientasi_penggunaan": "1",
                "sektor_ekonomi": "01469",
                "lokasi_proyek": "33.03",
                "nilai_proyek": 550_000_000,
                "jenis_suku_bunga": "1",
                "jenis_laporan_agunan": "19",
                "skim_akad_kredit": "1",
                "kredit_program": "1",
                "golongan_penjamin": "1",
                "bmpk": "1",
                "golongan_nasabah": "1"
            }),
            &analis,
        )
        .await,
        StatusCode::OK,
        "put sandi kredit",
    )?;
    ensure!(
        sandi.json()["kategori_debitur"] == "1",
        "sandi kategori: {}",
        sandi.json()
    );
    ok(
        get_json(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/sandi-kredit"),
            &ao,
        )
        .await,
        StatusCode::OK,
        "get sandi kredit",
    )?;
    ok(
        get_json(&h.app, "/api/v1/ref/sandi-kredit", &ao).await,
        StatusCode::OK,
        "sandi refs",
    )?;

    // Simulasi: compute, save, read, PDF.
    let sim_body = json!({
        "jumlah_kredit": 550_000_000,
        "jangka_waktu": 24,
        "suku_bunga": 9,
        "sistem_angsuran": "flat",
        "tanggal_realisasi": "2026-09-16"
    });
    let computed = ok(
        post_json_as(&h.app, "/api/v1/simulasi", sim_body.clone(), &ao).await,
        StatusCode::OK,
        "simulasi compute",
    )?;
    let rows = computed.json()["hasil"]
        .as_array()
        .ok_or_else(|| format!("simulasi hasil: {}", computed.json()))?;
    ensure!(rows.len() == 24, "simulasi rows: {}", rows.len());
    let first_total = rows[0]["total"]
        .as_f64()
        .ok_or_else(|| format!("simulasi first total: {}", rows[0]))?;
    ensure!(
        approx(first_total, 27_041_700.0, 1.0),
        "simulasi first total: {first_total}"
    );

    let saved = ok(
        post_json_as(&h.app, "/api/v1/simulasi/simpan", sim_body, &ao).await,
        StatusCode::CREATED,
        "simulasi save",
    )?;
    let sim_id = str_field(&saved, "id")?.to_string();
    ok(
        get_json(&h.app, &format!("/api/v1/simulasi/{sim_id}/hasil"), &ao).await,
        StatusCode::OK,
        "simulasi hasil",
    )?;
    let sim_pdf = send(
        &h.app,
        get_as(
            "/api/v1/simulasi/pdf?jumlah_kredit=550000000&jangka_waktu=24&suku_bunga=9&sistem_angsuran=flat&tanggal_realisasi=2026-09-16",
            &ao,
        ),
    )
    .await;
    ensure!(
        sim_pdf.status == StatusCode::OK,
        "simulasi pdf: {} {}",
        sim_pdf.status,
        sim_pdf.json()
    );
    assert_pdf(&sim_pdf, "simulasi pdf")?;

    // Laporan: catalog and both PDF paths.
    let catalog = ok(
        get_json(&h.app, "/api/v1/laporan/catalog", &ao).await,
        StatusCode::OK,
        "laporan catalog",
    )?;
    let catalog_count: usize = catalog.json()["jenis"]
        .as_array()
        .map(|groups| {
            groups
                .iter()
                .map(|g| g["laporan"].as_array().map(Vec::len).unwrap_or(0))
                .sum()
        })
        .unwrap_or(0);
    ensure!(
        catalog_count == 35,
        "laporan catalog count: {catalog_count}"
    );

    let rendered = post_json_as(
        &h.app,
        "/api/v1/laporan/render",
        json!({
            "jenis": "ANALISA",
            "nama_laporan": 10,
            "id_debitur": cif_main,
            "id_kredit": credit_id,
            "page_breaks": ["pb1"]
        }),
        &ao,
    )
    .await;
    ensure!(
        rendered.status == StatusCode::OK,
        "laporan render: {} {}",
        rendered.status,
        rendered.json()
    );
    assert_pdf(&rendered, "laporan render")?;

    let alias_pdf = send(
        &h.app,
        get_as(
            &format!("/api/v1/laporan/10/pdf?id_debitur={cif_main}&id_kredit={credit_id}"),
            &ao,
        ),
    )
    .await;
    ensure!(
        alias_pdf.status == StatusCode::OK,
        "laporan pdf alias: {} {}",
        alias_pdf.status,
        alias_pdf.json()
    );
    assert_pdf(&alias_pdf, "laporan pdf alias")?;

    // Ajukan, committee dispositions/decision, then status transitions.
    let submitted = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/ajukan"),
            json!({}),
            &ao,
        )
        .await,
        StatusCode::OK,
        "ajukan permohonan",
    )?;
    ensure!(
        submitted.json()["status"] == "DIAJUKAN",
        "ajukan status: {}",
        submitted.json()
    );

    let committee = ok(
        get_json(&h.app, "/api/v1/komite", &ao).await,
        StatusCode::OK,
        "komite list",
    )?;
    ensure!(
        committee.json()["total"].as_i64().unwrap_or(0) >= 1,
        "komite list total: {}",
        committee.json()
    );

    let komite_detail = ok(
        get_json(&h.app, &format!("/api/v1/komite/{credit_id}"), &ao).await,
        StatusCode::OK,
        "komite detail",
    )?;
    ensure!(
        komite_detail.json()["putusan"]["status"] == "SUBMITTED",
        "komite initial status: {}",
        komite_detail.json()
    );

    let bisnis = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/komite/{credit_id}/disposisi"),
            json!({"divisi": 1, "keputusan": 1, "catatan": "Layak dilanjut"}),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "disposisi bisnis",
    )?;
    ensure!(
        bisnis.json()["divisi"].as_i64() == Some(1),
        "disposisi bisnis: {}",
        bisnis.json()
    );
    let analis_disposition = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/komite/{credit_id}/disposisi"),
            json!({"divisi": 2, "keputusan": 1, "catatan": "Analisa OK"}),
            &analis,
        )
        .await,
        StatusCode::CREATED,
        "disposisi analis",
    )?;
    ensure!(
        analis_disposition.json()["divisi"].as_i64() == Some(2),
        "disposisi analis: {}",
        analis_disposition.json()
    );

    let decision = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/komite/{credit_id}/putusan"),
            json!({"keputusan": 3, "catatan": "Disetujui"}),
            &kacab,
        )
        .await,
        StatusCode::CREATED,
        "putusan komite",
    )?;
    ensure!(
        decision.json()["status"] == "DECIDED",
        "putusan status: {}",
        decision.json()
    );

    let approved = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/status"),
            json!({"status": "PERSETUJUAN_KOMITE"}),
            &kacab,
        )
        .await,
        StatusCode::OK,
        "status -> PERSETUJUAN_KOMITE",
    )?;
    ensure!(
        approved.json()["status"] == "PERSETUJUAN_KOMITE",
        "approval status: {}",
        approved.json()
    );

    ok(
        patch_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}"),
            json!({
                "realisasi": "2026-09-16",
                "nomor_persetujuan_kredit": "SPK/2026/001"
            }),
            &ao,
        )
        .await,
        StatusCode::OK,
        "patch realisasi",
    )?;

    let realized = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/permohonan/{credit_id}/status"),
            json!({"status": "REALISASI"}),
            &kacab,
        )
        .await,
        StatusCode::OK,
        "status -> REALISASI",
    )?;
    ensure!(
        realized.json()["status"] == "REALISASI",
        "realisasi status: {}",
        realized.json()
    );
    ensure!(
        realized.json()["jatuh_tempo"].as_str() == Some("2028-09-16"),
        "jatuh_tempo: {}",
        realized.json()
    );
    ensure!(
        realized.json()["realisasi"].as_str() == Some("2026-09-16"),
        "realisasi date: {}",
        realized.json()
    );

    Ok(())
}

// ---------------------------------------------------------------------------
// Routing and security headers.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn routing_security_headers_and_cors() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let h = Harness::new(state).await;
    let result = run_security(&h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("routing_security_headers_and_cors: {e}");
    }
}

async fn run_security(h: &Harness) -> Result<(), String> {
    let health = ok(
        send(
            &h.app,
            json_request(Method::GET, "/healthz", None, None, None),
        )
        .await,
        StatusCode::OK,
        "healthz",
    )?;
    ensure!(
        health.json()["status"] == "ok" && health.json()["db"] == "ok",
        "healthz body: {}",
        health.json()
    );
    let csp = health.header("content-security-policy").unwrap_or("");
    ensure!(
        csp.contains("default-src 'self'") && csp.contains("frame-ancestors 'none'"),
        "content-security-policy: {csp:?}"
    );
    ensure!(
        health.header("x-content-type-options") == Some("nosniff"),
        "x-content-type-options: {:?}",
        health.header("x-content-type-options")
    );
    ensure!(
        health.header("x-frame-options") == Some("DENY"),
        "x-frame-options: {:?}",
        health.header("x-frame-options")
    );
    ensure!(
        health.header("referrer-policy") == Some("no-referrer"),
        "referrer-policy: {:?}",
        health.header("referrer-policy")
    );
    ensure!(
        health
            .header("strict-transport-security")
            .is_some_and(|v| v.contains("max-age=31536000")),
        "strict-transport-security: {:?}",
        health.header("strict-transport-security")
    );
    ensure!(
        health.header("cache-control") == Some("no-store"),
        "cache-control: {:?}",
        health.header("cache-control")
    );

    let missing = send(
        &h.app,
        json_request(Method::GET, "/api/v1/tidak-ada", None, None, None),
    )
    .await;
    ensure!(
        missing.status == StatusCode::NOT_FOUND,
        "unknown api path: {} {}",
        missing.status,
        missing.json()
    );
    ensure!(
        missing.error_code() == Some("NOT_FOUND"),
        "unknown api error code: {}",
        missing.json()
    );

    let preflight = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/v1/auth/login")
        .header(header::ORIGIN, &h.origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
        .body(Body::empty())
        .expect("preflight request");
    let cors = send(&h.app, preflight).await;
    ensure!(
        cors.status.is_success(),
        "cors preflight: {} {}",
        cors.status,
        cors.json()
    );
    ensure!(
        cors.header("access-control-allow-origin") == Some(h.origin.as_str()),
        "access-control-allow-origin: {:?}",
        cors.header("access-control-allow-origin")
    );

    Ok(())
}
