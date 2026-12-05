//! Coverage for `POST /api/v1/pengguna`: pure validators plus a database-backed
//! end-to-end flow (create, audit, login, forced change, duplicates, roles).
//!
//! The pure tests exercise the exported helpers directly. The end-to-end test
//! prints a skip line and returns when no database is reachable, so a bare
//! checkout still passes.
//!
//! Isolation: the two callers and every user the endpoint creates are inserted
//! or tracked by this test and deleted in cleanup. Reference and seed rows are
//! never touched.

#[allow(unused_assignments)]
mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use analisa_kredit::create_app;
use analisa_kredit::modules::auth::{
    ROLES, check_password_policy, check_password_policy_for, hash_password,
};
use analisa_kredit::modules::user::{
    validate_email, validate_kode_kantor, validate_kode_wilayah, validate_nama, validate_no_hp,
    validate_role, validate_username,
};
use analisa_kredit::state::AppState;

use common::{Reply, db_state, json_request, send, unique_suffix};

/// Password shared by the temporary callers. It never leaves the test.
const TEST_PASSWORD: &str = "UmPass12345";

macro_rules! ensure {
    ($cond:expr, $($arg:tt)*) => {
        if !$cond {
            return Err(format!($($arg)*));
        }
    };
}

fn field_keys(err: &analisa_kredit::error::ApiError) -> Vec<String> {
    err.fields
        .as_ref()
        .map(|fields| fields.keys().cloned().collect())
        .unwrap_or_default()
}

fn contains_key_recursive(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(map) => {
            map.contains_key(key) || map.values().any(|v| contains_key_recursive(v, key))
        }
        Value::Array(items) => items.iter().any(|v| contains_key_recursive(v, key)),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Pure validation
// ---------------------------------------------------------------------------

#[test]
fn username_accepts_allowed_shapes() {
    assert_eq!(validate_username("deni_n").unwrap(), "deni_n");
    assert_eq!(validate_username("a.b-c_1").unwrap(), "a.b-c_1");
    assert_eq!(validate_username("  deni_n  ").unwrap(), "deni_n");
}

#[test]
fn username_rejects_short_long_and_forbidden_chars() {
    for raw in ["ab", "a".repeat(33).as_str(), "deni n", "denié", "deni@n"] {
        let err = validate_username(raw).unwrap_err();
        assert!(
            err.fields
                .as_ref()
                .is_some_and(|f| f.contains_key("username")),
            "username {raw:?} must report a username field"
        );
    }
}

#[test]
fn nama_trims_and_enforces_length() {
    assert_eq!(validate_nama("  Deni  ").unwrap(), "Deni");
    assert!(validate_nama("").is_err());
    assert!(validate_nama("   ").is_err());

    let max = "a".repeat(100);
    assert_eq!(validate_nama(&max).unwrap(), max);

    let too_long = "a".repeat(101);
    let err = validate_nama(&too_long).unwrap_err();
    assert!(field_keys(&err).contains(&"nama".to_string()));
}

#[test]
fn role_accepts_every_known_role() {
    for role in ROLES {
        assert_eq!(validate_role(role).unwrap(), role);
    }
}

#[test]
fn role_rejects_unknown_lowercase_and_empty() {
    for raw in ["ao", "SUPERADMIN", ""] {
        let err = validate_role(raw).unwrap_err();
        assert!(
            field_keys(&err).contains(&"role".to_string()),
            "role {raw:?} must report a role field"
        );
    }
}

#[test]
fn email_canonicalises_absent_values_to_none() {
    assert_eq!(validate_email(None).unwrap(), None);
    assert_eq!(validate_email(Some("")).unwrap(), None);
    assert_eq!(validate_email(Some("   ")).unwrap(), None);
}

#[test]
fn email_accepts_valid_address_and_trims() {
    assert_eq!(
        validate_email(Some("  deni@example.com  ")).unwrap(),
        Some("deni@example.com".to_string())
    );
}

#[test]
fn email_rejects_malformed_addresses() {
    for raw in [
        "deni",
        "deni@",
        "@example.com",
        "deni @example.com",
        "deni@example",
        "deni@@example.com",
    ] {
        let err = validate_email(Some(raw)).unwrap_err();
        assert!(
            field_keys(&err).contains(&"email".to_string()),
            "email {raw:?} must report an email field"
        );
    }
}

#[test]
fn email_rejects_domain_with_leading_dot() {
    let err = validate_email(Some("deni@.com")).unwrap_err();
    assert!(
        field_keys(&err).contains(&"email".to_string()),
        "email \"deni@.com\" must report an email field"
    );
}

#[test]
fn no_hp_canonicalises_absent_values_to_none() {
    assert_eq!(validate_no_hp(None).unwrap(), None);
    assert_eq!(validate_no_hp(Some("")).unwrap(), None);
}

#[test]
fn no_hp_accepts_digits_and_leading_plus() {
    assert_eq!(
        validate_no_hp(Some("08123456789")).unwrap(),
        Some("08123456789".to_string())
    );
    assert_eq!(
        validate_no_hp(Some("+628123456789")).unwrap(),
        Some("+628123456789".to_string())
    );
}

#[test]
fn no_hp_rejects_wrong_shape() {
    for raw in ["0812345", "0812345678901234", "08123abc", "0812 3456"] {
        let err = validate_no_hp(Some(raw)).unwrap_err();
        assert!(
            field_keys(&err).contains(&"no_hp".to_string()),
            "no_hp {raw:?} must report a no_hp field"
        );
    }
}

#[test]
fn kode_kantor_trims_and_enforces_max_length() {
    assert_eq!(validate_kode_kantor(" 1075 ").unwrap(), "1075");
    assert_eq!(validate_kode_kantor("1234567890").unwrap(), "1234567890");
    assert!(validate_kode_kantor("").is_err());
    assert!(validate_kode_kantor("12345678901").is_err());
}

#[test]
fn kode_wilayah_canonicalises_absent_and_enforces_max_length() {
    assert_eq!(validate_kode_wilayah(None).unwrap(), None);
    assert_eq!(validate_kode_wilayah(Some("")).unwrap(), None);
    assert_eq!(validate_kode_wilayah(Some("   ")).unwrap(), None);
    assert_eq!(
        validate_kode_wilayah(Some("3303")).unwrap(),
        Some("3303".to_string())
    );
    assert_eq!(
        validate_kode_wilayah(Some("1234567890")).unwrap(),
        Some("1234567890".to_string())
    );
    assert!(validate_kode_wilayah(Some("12345678901")).is_err());
}

#[test]
fn control_characters_are_rejected_per_field() {
    let nama = validate_nama("Analis\u{0000}Uji").unwrap_err();
    assert!(
        field_keys(&nama).contains(&"nama".to_string()),
        "nama with NUL must report a nama field"
    );

    let email = validate_email(Some("deni\u{0000}@example.com")).unwrap_err();
    assert!(
        field_keys(&email).contains(&"email".to_string()),
        "email with NUL must report an email field"
    );

    let kantor = validate_kode_kantor("1075\u{0000}").unwrap_err();
    assert!(
        field_keys(&kantor).contains(&"kode_kantor".to_string()),
        "kode_kantor with NUL must report a kode_kantor field"
    );

    let wilayah = validate_kode_wilayah(Some("3303\u{0007}")).unwrap_err();
    assert!(
        field_keys(&wilayah).contains(&"kode_wilayah".to_string()),
        "kode_wilayah with a control char must report a kode_wilayah field"
    );
}

#[test]
fn password_policy_for_uses_the_supplied_field_key() {
    let err = check_password_policy_for("password", "pendek", "deni_analis").unwrap_err();
    let keys = field_keys(&err);
    assert!(
        keys.contains(&"password".to_string()),
        "expected a password field, got {keys:?}"
    );
    assert!(
        !keys.contains(&"password_baru".to_string()),
        "the create endpoint must not report password_baru, got {keys:?}"
    );
}

#[test]
fn password_policy_keeps_password_baru_for_the_account_flow() {
    let err = check_password_policy("pendek", "deni_analis").unwrap_err();
    let keys = field_keys(&err);
    assert!(
        keys.contains(&"password_baru".to_string()),
        "expected password_baru, got {keys:?}"
    );
}

// ---------------------------------------------------------------------------
// Database-backed end-to-end flow
// ---------------------------------------------------------------------------

async fn db_or_skip() -> Option<AppState> {
    let state = db_state().await;
    if state.is_none() {
        eprintln!("SKIP user_test: DATABASE_URL/Postgres not reachable");
    }
    state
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

struct PenggunaHarness {
    app: Router,
    pool: PgPool,
    office: String,
    usernames: Vec<String>,
    ids: Vec<Uuid>,
}

impl PenggunaHarness {
    async fn new(state: AppState) -> Result<Self, String> {
        let app = create_app(state.clone());
        let office: String =
            sqlx::query_scalar("SELECT kode FROM ref_kantor WHERE aktif ORDER BY kode LIMIT 1")
                .fetch_one(&state.pool)
                .await
                .map_err(|e| format!("select active ref_kantor: {e}"))?;
        Ok(Self {
            app,
            pool: state.pool.clone(),
            office,
            usernames: Vec::new(),
            ids: Vec::new(),
        })
    }

    fn track(&mut self, username: &str, id: Uuid) {
        self.usernames.push(username.to_string());
        self.ids.push(id);
    }

    async fn login(&self, username: &str, password: &str) -> Result<String, String> {
        let reply = send(
            &self.app,
            json_request(
                Method::POST,
                "/api/v1/auth/login",
                Some(json!({"username": username, "password": password})),
                None,
                None,
            ),
        )
        .await;
        let reply = ok(reply, StatusCode::OK, &format!("login {username}"))?;
        reply
            .json()
            .get("access_token")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("login {username}: no access_token body={}", reply.json()))
    }

    /// Inserts a dedicated user with the forced change already cleared and
    /// returns `(username, id, access_token)`.
    async fn add_user(&mut self, role: &str) -> Result<(String, Uuid, String), String> {
        let username = format!("um-{}-{}", role.to_lowercase(), unique_suffix());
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
        .bind(format!("Uji {role}"))
        .bind(role)
        .bind(&self.office)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("insert user {username}: {e}"))?;
        self.track(&username, id);
        let token = self.login(&username, TEST_PASSWORD).await?;
        Ok((username, id, token))
    }

    async fn post(&self, body: Value, token: &str) -> Reply {
        send(
            &self.app,
            json_request(
                Method::POST,
                "/api/v1/pengguna",
                Some(body),
                Some(token),
                None,
            ),
        )
        .await
    }

    /// A create request carrying a chosen `X-Forwarded-For` value.
    async fn post_with_xff(&self, body: Value, token: &str, xff: &str) -> Reply {
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/pengguna")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header("x-forwarded-for", xff)
            .body(Body::from(
                serde_json::to_vec(&body).expect("serialize request body"),
            ))
            .expect("request");
        send(&self.app, req).await
    }

    fn create_body(&self, username: &str) -> Value {
        json!({
            "username": username,
            "password": "AnalisPass123",
            "nama": "Analis Uji",
            "role": "ANALIS",
            "kode_kantor": self.office,
            "email": "analis@example.com",
            "no_hp": "08123456789",
            "kode_wilayah": "3303",
        })
    }

    async fn scenario(&mut self) -> Result<(), String> {
        let (admin_username, admin_id, admin) = self.add_user("ADMIN").await?;
        let (_ao_username, _ao_id, ao) = self.add_user("AO").await?;

        // Happy path: every field present.
        let username = format!("um-analis-{}", unique_suffix());
        let created = ok(
            self.post(self.create_body(&username), &admin).await,
            StatusCode::CREATED,
            "create user",
        )?;
        let body = created.json();
        // Track before asserting so a later failure cannot leak the row.
        let created_id = body["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("create user: bad id in {body}"))?;
        self.track(&username, created_id);
        ensure!(
            body["username"] == json!(username),
            "username mismatch: {body}"
        );
        ensure!(body["nama"] == "Analis Uji", "nama mismatch: {body}");
        ensure!(body["email"] == "analis@example.com", "email: {body}");
        ensure!(body["no_hp"] == "08123456789", "no_hp: {body}");
        ensure!(body["role"] == "ANALIS", "role: {body}");
        ensure!(body["kode_kantor"] == json!(self.office), "office: {body}");
        ensure!(body["kode_wilayah"] == "3303", "wilayah: {body}");
        ensure!(body["aktif"] == true, "new user must be aktip: {body}");
        ensure!(
            body["must_change_password"] == true,
            "new user must be forced to change password: {body}"
        );
        ensure!(body["created_at"].is_string(), "created_at: {body}");
        ensure!(
            !contains_key_recursive(body, "password")
                && !contains_key_recursive(body, "password_hash"),
            "response must not leak credentials: {body}"
        );

        // The create is audited under the ADMIN caller's identity.
        let (aksi, entitas, aktor, aktor_id, perubahan): (
            String,
            String,
            String,
            Option<Uuid>,
            Option<Value>,
        ) = sqlx::query_as(
            "SELECT aksi, entitas, aktor, aktor_id, perubahan
               FROM audit_log WHERE entitas_id=$1 ORDER BY id DESC LIMIT 1",
        )
        .bind(created_id.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("audit row for {created_id}: {e}"))?;
        ensure!(
            aksi == "CREATE" && entitas == "pengguna",
            "audit mismatch: ({aksi}, {entitas})"
        );
        ensure!(
            aktor == admin_username,
            "audit aktor {aktor} != admin {admin_username}"
        );
        ensure!(
            aktor_id == Some(admin_id),
            "audit aktor_id {aktor_id:?} != admin {admin_id}"
        );
        let perubahan = perubahan.ok_or_else(|| "audit perubahan is NULL".to_string())?;
        let mut keys: Vec<&str> = perubahan
            .as_object()
            .ok_or_else(|| format!("audit perubahan is not an object: {perubahan}"))?
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        ensure!(
            keys == ["kode_kantor", "nama", "role", "username"].to_vec(),
            "unexpected audit keys: {keys:?}"
        );
        ensure!(
            perubahan["username"] == json!(username) && perubahan["nama"] == "Analis Uji",
            "audit identity mismatch: {perubahan}"
        );
        ensure!(
            perubahan["role"] == "ANALIS" && perubahan["kode_kantor"] == json!(self.office),
            "audit role/office mismatch: {perubahan}"
        );
        ensure!(
            !contains_key_recursive(&perubahan, "password")
                && !contains_key_recursive(&perubahan, "password_hash"),
            "audit must not contain credentials: {perubahan}"
        );

        // The new user can log in, carries the forced-change flag, and every
        // guarded route is blocked until the password is changed.
        let login = ok(
            send(
                &self.app,
                json_request(
                    Method::POST,
                    "/api/v1/auth/login",
                    Some(json!({"username": username, "password": "AnalisPass123"})),
                    None,
                    None,
                ),
            )
            .await,
            StatusCode::OK,
            "login new user",
        )?;
        ensure!(
            login.json()["pengguna"]["role"] == "ANALIS",
            "login role: {}",
            login.json()
        );
        ensure!(
            login.json()["pengguna"]["must_change_password"] == true,
            "login flag: {}",
            login.json()
        );
        let new_token = login.json()["access_token"]
            .as_str()
            .ok_or_else(|| format!("login new user: no access_token body={}", login.json()))?;
        let guarded = send(
            &self.app,
            json_request(
                Method::GET,
                "/api/v1/ref/kantor",
                None,
                Some(new_token),
                None,
            ),
        )
        .await;
        ensure!(
            guarded.status == StatusCode::FORBIDDEN,
            "guarded read before change: {} body={}",
            guarded.status,
            guarded.json()
        );
        ensure!(
            guarded.error_code() == Some("FORBIDDEN"),
            "guarded code: {}",
            guarded.json()
        );
        ensure!(
            guarded.json()["error"]["message"] == "Password wajib diganti.",
            "guarded message: {}",
            guarded.json()
        );

        // A duplicate username is rejected, case-insensitively.
        let dupe = self.post(self.create_body(&username), &admin).await;
        ensure!(
            dupe.status == StatusCode::CONFLICT && dupe.error_code() == Some("CONFLICT"),
            "duplicate: {} body={}",
            dupe.status,
            dupe.json()
        );
        ensure!(
            dupe.json()["error"]["fields"]["username"].is_string(),
            "duplicate must report a username field: {}",
            dupe.json()
        );

        let upper = username.to_uppercase();
        let dupe_case = self.post(self.create_body(&upper), &admin).await;
        ensure!(
            dupe_case.status == StatusCode::CONFLICT,
            "case-insensitive duplicate {upper}: {} body={}",
            dupe_case.status,
            dupe_case.json()
        );

        // Only ADMIN may create users.
        let forbidden = self
            .post(
                self.create_body(&format!("um-denied-{}", unique_suffix())),
                &ao,
            )
            .await;
        ensure!(
            forbidden.status == StatusCode::FORBIDDEN
                && forbidden.error_code() == Some("FORBIDDEN"),
            "non-admin create: {} body={}",
            forbidden.status,
            forbidden.json()
        );

        // Validation errors land under the right field.
        let mut invalid_role = self.create_body(&format!("um-role-{}", unique_suffix()));
        invalid_role["role"] = json!("ao");
        let reply = self.post(invalid_role, &admin).await;
        ensure!(
            reply.status == StatusCode::BAD_REQUEST
                && reply.error_code() == Some("VALIDATION_ERROR"),
            "invalid role: {} body={}",
            reply.status,
            reply.json()
        );
        ensure!(
            reply.json()["error"]["fields"]["role"].is_string(),
            "invalid role field: {}",
            reply.json()
        );

        let mut weak = self.create_body(&format!("um-weak-{}", unique_suffix()));
        weak["password"] = json!("pendek");
        let reply = self.post(weak, &admin).await;
        ensure!(
            reply.status == StatusCode::BAD_REQUEST,
            "weak password: {} body={}",
            reply.status,
            reply.json()
        );
        let fields = reply.json()["error"]["fields"]
            .as_object()
            .ok_or_else(|| format!("weak password: no fields in {}", reply.json()))?;
        ensure!(
            fields.contains_key("password"),
            "weak password must report password: {}",
            reply.json()
        );
        ensure!(
            !fields.contains_key("password_baru"),
            "create must not report password_baru: {}",
            reply.json()
        );

        let mut unknown_office = self.create_body(&format!("um-office-{}", unique_suffix()));
        unknown_office["kode_kantor"] = json!("ZZZZ");
        let reply = self.post(unknown_office, &admin).await;
        ensure!(
            reply.status == StatusCode::NOT_FOUND && reply.error_code() == Some("NOT_FOUND"),
            "unknown office: {} body={}",
            reply.status,
            reply.json()
        );

        // Optional fields omitted come back as null.
        let optional_username = format!("um-optional-{}", unique_suffix());
        let reply = self
            .post(
                json!({
                    "username": optional_username,
                    "password": "OptionalPass123",
                    "nama": "Tanpa Opsional",
                    "role": "ANALIS",
                    "kode_kantor": self.office,
                }),
                &admin,
            )
            .await;
        let reply = ok(reply, StatusCode::CREATED, "create optional fields")?;
        let optional = reply.json();
        let optional_id = optional["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("create optional: bad id in {optional}"))?;
        self.track(&optional_username, optional_id);
        ensure!(
            optional["email"].is_null()
                && optional["no_hp"].is_null()
                && optional["kode_wilayah"].is_null(),
            "omitted optional fields must be null: {optional}"
        );

        // KEPALA_WILAYAH is only valid together with a kode_wilayah.
        let kw_username = format!("um-kw-{}", unique_suffix());
        let mut without_wilayah = self.create_body(&kw_username);
        without_wilayah["role"] = json!("KEPALA_WILAYAH");
        without_wilayah
            .as_object_mut()
            .ok_or_else(|| "create_body is not an object".to_string())?
            .remove("kode_wilayah");
        let reply = self.post(without_wilayah, &admin).await;
        ensure!(
            reply.status == StatusCode::BAD_REQUEST
                && reply.error_code() == Some("VALIDATION_ERROR"),
            "kepala wilayah without kode_wilayah: {} body={}",
            reply.status,
            reply.json()
        );
        ensure!(
            reply.json()["error"]["fields"]["kode_wilayah"].is_string(),
            "kepala wilayah must report kode_wilayah: {}",
            reply.json()
        );

        let mut with_wilayah = self.create_body(&kw_username);
        with_wilayah["role"] = json!("KEPALA_WILAYAH");
        let reply = ok(
            self.post(with_wilayah, &admin).await,
            StatusCode::CREATED,
            "create kepala wilayah",
        )?;
        let kepala = reply.json();
        let kepala_id = kepala["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("create kepala wilayah: bad id in {kepala}"))?;
        self.track(&kw_username, kepala_id);
        ensure!(
            kepala["role"] == "KEPALA_WILAYAH",
            "kepala wilayah role: {kepala}"
        );

        // A soft-deleted username still occupies the unique index.
        let soft_username = format!("um-soft-{}", unique_suffix());
        let reply = ok(
            self.post(self.create_body(&soft_username), &admin).await,
            StatusCode::CREATED,
            "create soft-delete user",
        )?;
        let soft = reply.json();
        let soft_id = soft["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("create soft-delete user: bad id in {soft}"))?;
        self.track(&soft_username, soft_id);
        sqlx::query("UPDATE pengguna SET deleted_at=now(), aktif=false WHERE id=$1")
            .bind(soft_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("soft-delete {soft_id}: {e}"))?;
        let reply = self.post(self.create_body(&soft_username), &admin).await;
        ensure!(
            reply.status == StatusCode::CONFLICT && reply.error_code() == Some("CONFLICT"),
            "soft-deleted duplicate: {} body={}",
            reply.status,
            reply.json()
        );
        ensure!(
            reply.json()["error"]["fields"]["username"].is_string(),
            "soft-deleted duplicate must report username: {}",
            reply.json()
        );

        // An unparseable X-Forwarded-For must not break the audit insert.
        let xff_username = format!("um-xff-{}", unique_suffix());
        let reply = ok(
            self.post_with_xff(self.create_body(&xff_username), &admin, "unknown")
                .await,
            StatusCode::CREATED,
            "create with invalid x-forwarded-for",
        )?;
        let xff = reply.json();
        let xff_id = xff["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("create with xff: bad id in {xff}"))?;
        self.track(&xff_username, xff_id);
        let audit_ip: Option<String> = sqlx::query_scalar(
            "SELECT ip::text FROM audit_log WHERE entitas_id=$1 ORDER BY id DESC LIMIT 1",
        )
        .bind(xff_id.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("audit ip for {xff_id}: {e}"))?;
        ensure!(
            audit_ip.is_none(),
            "invalid X-Forwarded-For must be stored as NULL, got {audit_ip:?}"
        );

        // A control character in nama is a validation error, never a 500.
        let mut control = self.create_body(&format!("um-ctrl-{}", unique_suffix()));
        control["nama"] = json!("Analis\u{0000}Uji");
        let reply = self.post(control, &admin).await;
        ensure!(
            reply.status == StatusCode::BAD_REQUEST
                && reply.error_code() == Some("VALIDATION_ERROR"),
            "control char nama: {} body={}",
            reply.status,
            reply.json()
        );
        ensure!(
            reply.json()["error"]["fields"]["nama"].is_string(),
            "control char nama must report nama: {}",
            reply.json()
        );

        Ok(())
    }

    /// Deletes only the users and audit rows this test created.
    async fn cleanup(&self) {
        if !self.usernames.is_empty()
            && let Err(e) = sqlx::query("DELETE FROM audit_log WHERE aktor = ANY($1::text[])")
                .bind(self.usernames.clone())
                .execute(&self.pool)
                .await
        {
            eprintln!("cleanup audit_log: {e}");
        }
        if !self.ids.is_empty() {
            // refresh_token rows cascade from pengguna.
            if let Err(e) = sqlx::query("DELETE FROM pengguna WHERE id = ANY($1::uuid[])")
                .bind(self.ids.clone())
                .execute(&self.pool)
                .await
            {
                eprintln!("cleanup pengguna: {e}");
            }
        }
    }
}

#[tokio::test]
async fn create_pengguna_end_to_end() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let mut harness = PenggunaHarness::new(state)
        .await
        .expect("active ref_kantor row is required for this test");
    let result = harness.scenario().await;
    harness.cleanup().await;
    if let Err(message) = result {
        panic!("create pengguna end-to-end: {message}");
    }
}

#[tokio::test]
async fn pengguna_role_check_matches_roles() {
    let Some(state) = db_or_skip().await else {
        return;
    };
    let definition: String = sqlx::query_scalar(
        "SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conname = 'pengguna_role_check'",
    )
    .fetch_one(&state.pool)
    .await
    .expect("pengguna_role_check constraint exists");
    for role in ROLES {
        assert!(
            definition.contains(&format!("'{role}'")),
            "role {role} missing from DB check: {definition}"
        );
    }
}
