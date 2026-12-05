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
use analisa_kredit::modules::debtor::{consume_cif_tx, release_cif_tx, reserve_cif_tx};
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

/// A 16-digit NIK that cannot collide with seed data or a parallel test.
fn unique_nik() -> String {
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
    nik: &str,
    nama_sesuai_id: &str,
    nama_lengkap: &str,
    nama_panggilan: &str,
    jenis_kelamin: &str,
    tanggal_lahir: &str,
) -> Value {
    json!({
        "nik": nik,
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
        json!({"nik": unique_nik()}),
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

    let nik_main = unique_nik();
    let nik_guarantor = unique_nik();

    // Debitur: create, detail, list. The server allocates the CIF.
    let created = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &nik_main,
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
        created.json()["nik"].as_str() == Some(nik_main.as_str()),
        "create debitur nik: {}",
        created.json()
    );
    let cif_main = str_field(&created, "cif")?.to_string();
    ensure!(
        cif_main.len() == 16 && cif_main.bytes().all(|b| b.is_ascii_digit()),
        "generated cif shape: {cif_main}"
    );
    h.track_cif(&cif_main);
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
                &nik_guarantor,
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
        guarantor.json()["nik"].as_str() == Some(nik_guarantor.as_str()),
        "guarantor nik: {}",
        guarantor.json()
    );
    let cif_guarantor = str_field(&guarantor, "cif")?.to_string();
    h.track_cif(&cif_guarantor);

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
// CIF allocator and reservations (DB-backed).
// ---------------------------------------------------------------------------

/// Takes the production advisory lock inside a caller-owned transaction that
/// will be rolled back, then clears every reservation row and the counter so the
/// next allocation is deterministic. Returns `false` when `0000000000000001` is
/// already a real debitur CIF, which makes the expected first number unprovable.
async fn reset_allocator(
    tx: &mut sqlx::Transaction<'_, sqlx::postgres::Postgres>,
) -> Result<bool, String> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('debitur.cif.alloc'))")
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("advisory lock: {e}"))?;
    let used: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM debitur WHERE cif = '0000000000000001'")
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| format!("check cif 1: {e}"))?;
    if used.is_some() {
        return Ok(false);
    }
    sqlx::query("DELETE FROM debitur_cif_reservation")
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("clear reservations: {e}"))?;
    sqlx::query("UPDATE debitur_cif_counter SET last_allocated=0 WHERE id=1")
        .execute(&mut **tx)
        .await
        .map_err(|e| format!("reset counter: {e}"))?;
    Ok(true)
}

/// POSTs a reservation and returns the server-issued CIF.
async fn reserve_cif(app: &Router, token: &str) -> Result<String, String> {
    let reply = ok(
        send(
            app,
            json_request(
                Method::POST,
                "/api/v1/cif-reservations",
                None,
                Some(token),
                None,
            ),
        )
        .await,
        StatusCode::OK,
        "reserve cif",
    )?;
    Ok(str_field(&reply, "cif")?.to_string())
}

#[tokio::test]
async fn cif_allocator_first_number_is_one() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_allocator_first(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cif_allocator_first_number_is_one: {e}");
    }
}

async fn run_allocator_first(h: &mut Harness) -> Result<(), String> {
    h.add_user("AO").await?;
    let owner = *h.user_ids.last().ok_or("reserve owner missing")?;
    let mut tx = h.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    if !reset_allocator(&mut tx).await? {
        tx.rollback().await.ok();
        eprintln!("SKIP cif_allocator_first_number_is_one: 0000000000000001 already used");
        return Ok(());
    }
    let reservation = reserve_cif_tx(&mut tx, owner)
        .await
        .map_err(|e| format!("reserve: {}", e.message))?;
    ensure!(
        reservation.cif == "0000000000000001",
        "first allocated cif: {}",
        reservation.cif
    );
    tx.rollback().await.map_err(|e| format!("rollback: {e}"))?;
    Ok(())
}

#[tokio::test]
async fn cif_allocator_reuses_released_number() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_allocator_reuse(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cif_allocator_reuses_released_number: {e}");
    }
}

async fn run_allocator_reuse(h: &mut Harness) -> Result<(), String> {
    let mut owners = Vec::new();
    for _ in 0..3 {
        h.add_user("AO").await?;
        owners.push(*h.user_ids.last().ok_or("reserve owner missing")?);
    }
    let mut tx = h.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    // The reuse assertion does not depend on CIF 1 being free, so keep going
    // even when the reset helper reports it is already used.
    let _ = reset_allocator(&mut tx).await?;
    let a = reserve_cif_tx(&mut tx, owners[0])
        .await
        .map_err(|e| format!("reserve A: {}", e.message))?;
    let b = reserve_cif_tx(&mut tx, owners[1])
        .await
        .map_err(|e| format!("reserve B: {}", e.message))?;
    ensure!(
        a.cif != b.cif,
        "two live reservations shared a cif: {}",
        a.cif
    );
    release_cif_tx(&mut tx, owners[0], &a.cif)
        .await
        .map_err(|e| format!("release A: {}", e.message))?;
    let c = reserve_cif_tx(&mut tx, owners[2])
        .await
        .map_err(|e| format!("reserve C: {}", e.message))?;
    ensure!(
        c.cif == a.cif,
        "released cif not reused: A={} B={} C={}",
        a.cif,
        b.cif,
        c.cif
    );
    tx.rollback().await.map_err(|e| format!("rollback: {e}"))?;
    Ok(())
}

#[tokio::test]
async fn cif_allocator_consume_rejects_expired_reservation() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_consume_expired(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cif_allocator_consume_rejects_expired_reservation: {e}");
    }
}

async fn run_consume_expired(h: &mut Harness) -> Result<(), String> {
    h.add_user("AO").await?;
    let owner = *h.user_ids.last().ok_or("reserve owner missing")?;
    let cif = unique_nik();
    // Insert and consume in one transaction, so no concurrent allocator can
    // reclaim the row between the two steps.
    let mut tx = h.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    sqlx::query(
        "INSERT INTO debitur_cif_reservation (cif, status, reserved_by, expires_at)
         VALUES ($1, 'RESERVED', $2, now() - interval '1 minute')",
    )
    .bind(&cif)
    .bind(owner)
    .execute(&mut *tx)
    .await
    .map_err(|e| format!("insert expired reservation: {e}"))?;
    let err = consume_cif_tx(&mut tx, owner, &cif)
        .await
        .err()
        .ok_or("expired reservation was consumed")?;
    tx.rollback().await.ok();
    ensure!(
        err.code == analisa_kredit::error::Code::Conflict,
        "expired consume code: {:?}",
        err.code
    );
    ensure!(
        err.fields
            .as_ref()
            .and_then(|f| f.get("cif"))
            .and_then(Value::as_str)
            == Some("kedaluwarsa"),
        "expired consume fields: {:?}",
        err.fields
    );
    Ok(())
}

#[tokio::test]
async fn cif_allocator_parallel_reservations_are_distinct() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_allocator_parallel(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cif_allocator_parallel_reservations_are_distinct: {e}");
    }
}

async fn run_allocator_parallel(h: &mut Harness) -> Result<(), String> {
    let mut owners = Vec::new();
    for _ in 0..4 {
        h.add_user("AO").await?;
        owners.push(*h.user_ids.last().ok_or("reserve owner missing")?);
    }
    let mut handles = Vec::new();
    for owner in owners {
        let pool = h.pool.clone();
        handles.push(tokio::spawn(async move {
            let mut tx = pool.begin().await.map_err(|e| format!("begin: {e}"))?;
            let reservation = reserve_cif_tx(&mut tx, owner)
                .await
                .map_err(|e| format!("reserve: {}", e.message))?;
            tx.commit().await.map_err(|e| format!("commit: {e}"))?;
            Ok::<String, String>(reservation.cif)
        }));
    }
    let mut cifs = Vec::new();
    for handle in handles {
        cifs.push(handle.await.map_err(|e| format!("join: {e}"))??);
    }
    let mut unique = cifs.clone();
    unique.sort();
    unique.dedup();
    ensure!(
        unique.len() == 4,
        "parallel reservations not distinct: {cifs:?}"
    );
    sqlx::query("DELETE FROM debitur_cif_reservation WHERE cif::text = ANY($1::text[])")
        .bind(&cifs)
        .execute(&h.pool)
        .await
        .map_err(|e| format!("cleanup reservations: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Create debitur: NIK validation, CIF reservation/consumption, allocation.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_debtor_rejects_unreserved_cif() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_unreserved_cif(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_rejects_unreserved_cif: {e}");
    }
}

async fn run_create_unreserved_cif(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let mut body = debtor_body(
        &unique_nik(),
        "BUDI SANTOSO",
        "Budi Santoso",
        "Budi",
        "l",
        "1985-04-12",
    );
    body["cif"] = json!(unique_nik());
    let reply = post_json_as(&h.app, "/api/v1/debitur", body, &ao).await;
    ensure!(
        reply.status == StatusCode::CONFLICT,
        "unreserved cif status: {} {}",
        reply.status,
        reply.json()
    );
    ensure!(
        reply.error_code() == Some("CONFLICT"),
        "unreserved cif code: {}",
        reply.json()
    );
    ensure!(
        reply.json()["error"]["fields"]["cif"] == "tidak tersedia",
        "unreserved cif field: {}",
        reply.json()
    );
    Ok(())
}

#[tokio::test]
async fn create_debtor_rejects_expired_cif_reservation() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_expired_reservation(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_rejects_expired_cif_reservation: {e}");
    }
}

async fn run_create_expired_reservation(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let owner = *h.user_ids.last().ok_or("reserve owner missing")?;
    let cif = unique_nik();
    // A large, non-sequential CIF: the allocator's next counter value always
    // sorts first, so the row is never stolen. A concurrent allocator may still
    // reclaim it to FREE lazily, which the endpoint also rejects with 409.
    sqlx::query(
        "INSERT INTO debitur_cif_reservation (cif, status, reserved_by, expires_at)
         VALUES ($1, 'RESERVED', $2, now() - interval '1 minute')
         ON CONFLICT (cif) DO UPDATE
            SET status='RESERVED', reserved_by=EXCLUDED.reserved_by,
                expires_at=EXCLUDED.expires_at",
    )
    .bind(&cif)
    .bind(owner)
    .execute(&h.pool)
    .await
    .map_err(|e| format!("insert expired reservation: {e}"))?;

    let mut body = debtor_body(
        &unique_nik(),
        "BUDI SANTOSO",
        "Budi Santoso",
        "Budi",
        "l",
        "1985-04-12",
    );
    body["cif"] = json!(cif);
    let reply = post_json_as(&h.app, "/api/v1/debitur", body, &ao).await;
    ensure!(
        reply.status == StatusCode::CONFLICT,
        "expired reservation status: {} {}",
        reply.status,
        reply.json()
    );
    ensure!(
        reply.error_code() == Some("CONFLICT"),
        "expired reservation code: {}",
        reply.json()
    );
    Ok(())
}

#[tokio::test]
async fn create_debtor_rejects_cif_reserved_by_another_user() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_foreign_reservation(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_rejects_cif_reserved_by_another_user: {e}");
    }
}

async fn run_create_foreign_reservation(h: &mut Harness) -> Result<(), String> {
    let (_owner_user, owner_token) = h.add_user("AO").await?;
    let (_other_user, other_token) = h.add_user("AO").await?;
    let cif = reserve_cif(&h.app, &owner_token).await?;

    let mut body = debtor_body(
        &unique_nik(),
        "BUDI SANTOSO",
        "Budi Santoso",
        "Budi",
        "l",
        "1985-04-12",
    );
    body["cif"] = json!(cif);
    let reply = post_json_as(&h.app, "/api/v1/debitur", body, &other_token).await;
    ensure!(
        reply.status == StatusCode::FORBIDDEN,
        "foreign reservation status: {} {}",
        reply.status,
        reply.json()
    );
    ensure!(
        reply.error_code() == Some("FORBIDDEN"),
        "foreign reservation code: {}",
        reply.json()
    );
    Ok(())
}

#[tokio::test]
async fn create_debtor_rejects_duplicate_nik() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_duplicate_nik(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_rejects_duplicate_nik: {e}");
    }
}

async fn run_create_duplicate_nik(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let nik = unique_nik();
    let first = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &nik,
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
        "create first debitur",
    )?;
    h.track_cif(str_field(&first, "cif")?);

    let second = post_json_as(
        &h.app,
        "/api/v1/debitur",
        debtor_body(&nik, "BUDI LAIN", "Budi Lain", "Budi", "l", "1985-04-12"),
        &ao,
    )
    .await;
    ensure!(
        second.status == StatusCode::CONFLICT,
        "duplicate nik status: {} {}",
        second.status,
        second.json()
    );
    ensure!(
        second.json()["error"]["fields"]["nik"] == "sudah terdaftar",
        "duplicate nik field: {}",
        second.json()
    );
    Ok(())
}

#[tokio::test]
async fn create_debtor_returns_generated_cif_and_submitted_nik() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_generated_cif(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_returns_generated_cif_and_submitted_nik: {e}");
    }
}

async fn run_create_generated_cif(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let nik = unique_nik();
    let reply = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &nik,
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
    let cif = str_field(&reply, "cif")?.to_string();
    ensure!(
        cif.len() == 16 && cif.bytes().all(|b| b.is_ascii_digit()),
        "generated cif shape: {cif}"
    );
    ensure!(
        reply.json()["nik"].as_str() == Some(nik.as_str()),
        "returned nik: {}",
        reply.json()
    );
    h.track_cif(&cif);
    Ok(())
}

#[tokio::test]
async fn create_debtor_consumes_reserved_cif() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_create_consumes_reserved(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("create_debtor_consumes_reserved_cif: {e}");
    }
}

async fn run_create_consumes_reserved(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let cif = reserve_cif(&h.app, &ao).await?;
    let nik = unique_nik();
    let mut body = debtor_body(
        &nik,
        "BUDI SANTOSO",
        "Budi Santoso",
        "Budi",
        "l",
        "1985-04-12",
    );
    body["cif"] = json!(cif);
    let created = ok(
        post_json_as(&h.app, "/api/v1/debitur", body, &ao).await,
        StatusCode::CREATED,
        "create with reserved cif",
    )?;
    ensure!(
        str_field(&created, "cif")? == cif.as_str(),
        "consumed cif: {}",
        created.json()
    );
    ensure!(
        created.json()["nik"].as_str() == Some(nik.as_str()),
        "consumed nik: {}",
        created.json()
    );
    h.track_cif(&cif);

    let left: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur_cif_reservation WHERE cif=$1")
        .bind(&cif)
        .fetch_optional(&h.pool)
        .await
        .map_err(|e| format!("reservation lookup: {e}"))?;
    ensure!(left.is_none(), "reservation row was not consumed for {cif}");

    let detail = ok(
        get_json(&h.app, &format!("/api/v1/debitur/{cif}"), &ao).await,
        StatusCode::OK,
        "detail by consumed cif",
    )?;
    ensure!(
        detail.json()["nik"].as_str() == Some(nik.as_str()),
        "detail nik: {}",
        detail.json()
    );
    Ok(())
}

#[tokio::test]
async fn release_cif_route_frees_the_number() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_release_route(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("release_cif_route_frees_the_number: {e}");
    }
}

async fn run_release_route(h: &mut Harness) -> Result<(), String> {
    let (_owner_user, owner) = h.add_user("AO").await?;
    let (_other_user, other) = h.add_user("AO").await?;
    let a = reserve_cif(&h.app, &owner).await?;
    let b = reserve_cif(&h.app, &owner).await?;
    ensure!(a != b, "two reservations shared a cif: {a}");

    let foreign = send(
        &h.app,
        json_request(
            Method::DELETE,
            &format!("/api/v1/cif-reservations/{a}"),
            None,
            Some(&other),
            None,
        ),
    )
    .await;
    ensure!(
        foreign.status == StatusCode::FORBIDDEN,
        "foreign release: {} {}",
        foreign.status,
        foreign.json()
    );

    let released = send(
        &h.app,
        json_request(
            Method::DELETE,
            &format!("/api/v1/cif-reservations/{a}"),
            None,
            Some(&owner),
            None,
        ),
    )
    .await;
    ensure!(
        released.status == StatusCode::NO_CONTENT,
        "owner release: {} {}",
        released.status,
        released.json()
    );

    let c = reserve_cif(&h.app, &owner).await?;
    ensure!(c == a, "released number not reused: A={a} B={b} C={c}");

    for cif in [b, c] {
        let _ = send(
            &h.app,
            json_request(
                Method::DELETE,
                &format!("/api/v1/cif-reservations/{cif}"),
                None,
                Some(&owner),
                None,
            ),
        )
        .await;
    }
    Ok(())
}

#[tokio::test]
async fn spouse_links_existing_debitur_only() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_spouse_relation_only(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("spouse_links_existing_debitur_only: {e}");
    }
}

async fn run_spouse_relation_only(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let nik_a = unique_nik();
    let nik_b = unique_nik();
    let a = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &nik_a,
                "SUAMI DEBITUR",
                "Suami Debitur",
                "Suami",
                "l",
                "1985-04-12",
            ),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debtor A",
    )?;
    let b = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(
                &nik_b,
                "ISTRI DEBITUR",
                "Istri Debitur",
                "Istri",
                "p",
                "1987-02-03",
            ),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debtor B",
    )?;
    let cif_a = str_field(&a, "cif")?.to_string();
    let cif_b = str_field(&b, "cif")?.to_string();
    h.track_cif(&cif_a);
    h.track_cif(&cif_b);

    let relation = json!({
        "pasangan_cif": cif_b,
        "status_pasangan": "1",
        "nomor_akta_perkawinan": "21/21/IV/1994"
    });
    let linked = ok(
        post_json_as(
            &h.app,
            &format!("/api/v1/debitur/{cif_a}/pasangan"),
            relation,
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "link existing spouse",
    )?;
    ensure!(
        linked.json()["pasangan"]["cif"].as_str() == Some(cif_b.as_str()),
        "linked partner: {}",
        linked.json()
    );

    // The relation endpoint must not touch the selected debtor's profile.
    let partner = ok(
        get_json(&h.app, &format!("/api/v1/debitur/{cif_b}"), &ao).await,
        StatusCode::OK,
        "partner detail after link",
    )?;
    ensure!(
        partner.json()["nik"].as_str() == Some(nik_b.as_str()),
        "partner nik changed: {}",
        partner.json()
    );
    ensure!(
        partner.json()["nama_sesuai_id"] == json!("ISTRI DEBITUR"),
        "partner name changed: {}",
        partner.json()
    );

    let missing = unique_nik();
    let reply = post_json_as(
        &h.app,
        &format!("/api/v1/debitur/{cif_a}/pasangan"),
        json!({
            "pasangan_cif": missing,
            "status_pasangan": "1",
            "nomor_akta_perkawinan": "22/22/IV/1994"
        }),
        &ao,
    )
    .await;
    ensure!(
        reply.status == StatusCode::UNPROCESSABLE_ENTITY,
        "unregistered partner: {} {}",
        reply.status,
        reply.json()
    );
    ensure!(
        reply.json()["error"]["fields"]["pasangan_cif"] == "belum terdaftar sebagai debitur",
        "unregistered partner field: {}",
        reply.json()
    );
    Ok(())
}

#[tokio::test]
async fn update_debtor_changes_nik_and_rejects_duplicate() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_update_nik(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("update_debtor_changes_nik_and_rejects_duplicate: {e}");
    }
}

async fn run_update_nik(h: &mut Harness) -> Result<(), String> {
    let (_user, ao) = h.add_user("AO").await?;
    let nik_a = unique_nik();
    let nik_b = unique_nik();
    let a = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(&nik_a, "DEBITUR A", "Debitur A", "A", "l", "1985-04-12"),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debtor A",
    )?;
    let b = ok(
        post_json_as(
            &h.app,
            "/api/v1/debitur",
            debtor_body(&nik_b, "DEBITUR B", "Debitur B", "B", "p", "1987-02-03"),
            &ao,
        )
        .await,
        StatusCode::CREATED,
        "create debtor B",
    )?;
    let cif_a = str_field(&a, "cif")?.to_string();
    let cif_b = str_field(&b, "cif")?.to_string();
    h.track_cif(&cif_a);
    h.track_cif(&cif_b);

    let duplicate = put_json_as(
        &h.app,
        &format!("/api/v1/debitur/{cif_a}"),
        json!({"nik": nik_b}),
        &ao,
    )
    .await;
    ensure!(
        duplicate.status == StatusCode::CONFLICT,
        "duplicate update: {} {}",
        duplicate.status,
        duplicate.json()
    );
    ensure!(
        duplicate.json()["error"]["fields"]["nik"] == "sudah terdaftar",
        "duplicate update field: {}",
        duplicate.json()
    );

    let fresh = unique_nik();
    let updated = ok(
        put_json_as(
            &h.app,
            &format!("/api/v1/debitur/{cif_a}"),
            json!({"nik": fresh}),
            &ao,
        )
        .await,
        StatusCode::OK,
        "update nik",
    )?;
    ensure!(
        updated.json()["nik"].as_str() == Some(fresh.as_str()),
        "updated nik: {}",
        updated.json()
    );
    Ok(())
}

#[tokio::test]
async fn cif_allocator_reclaims_expired_and_reuses_smallest() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut h = Harness::new(state).await;
    let result = run_allocator_reclaim(&mut h).await;
    h.cleanup().await;
    if let Err(e) = result {
        panic!("cif_allocator_reclaims_expired_and_reuses_smallest: {e}");
    }
}

async fn run_allocator_reclaim(h: &mut Harness) -> Result<(), String> {
    let mut owners = Vec::new();
    for _ in 0..2 {
        h.add_user("AO").await?;
        owners.push(*h.user_ids.last().ok_or("reserve owner missing")?);
    }
    let mut tx = h.pool.begin().await.map_err(|e| format!("begin: {e}"))?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('debitur.cif.alloc'))")
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("advisory lock: {e}"))?;
    sqlx::query("DELETE FROM debitur_cif_reservation")
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("clear reservations: {e}"))?;
    sqlx::query("UPDATE debitur_cif_counter SET last_allocated=9000000000000005 WHERE id=1")
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("set counter: {e}"))?;
    for (cif, owner) in [
        ("9000000000000003", owners[0]),
        ("9000000000000005", owners[1]),
    ] {
        sqlx::query(
            "INSERT INTO debitur_cif_reservation (cif, status, reserved_by, expires_at)
             VALUES ($1, 'RESERVED', $2, now() - interval '1 minute')",
        )
        .bind(cif)
        .bind(owner)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("insert expired {cif}: {e}"))?;
    }

    let first = reserve_cif_tx(&mut tx, owners[0])
        .await
        .map_err(|e| format!("reserve smallest: {}", e.message))?;
    ensure!(
        first.cif == "9000000000000003",
        "smallest free not reissued: {}",
        first.cif
    );
    let second = reserve_cif_tx(&mut tx, owners[1])
        .await
        .map_err(|e| format!("reserve next: {}", e.message))?;
    ensure!(
        second.cif == "9000000000000005",
        "second free not reissued: {}",
        second.cif
    );
    tx.rollback().await.map_err(|e| format!("rollback: {e}"))?;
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
