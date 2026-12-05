//! Claim set, access-token issuing, and the extractor that verifies a bearer token.

use super::*;

pub const ROLES: [&str; 9] = [
    "ADMIN",
    "AO",
    "ANALIS",
    "KOMITE",
    "KEPALA_CABANG",
    "KEPALA_WILAYAH",
    "DIREKTUR_BISNIS",
    "DIREKTUR_UTAMA",
    "AUDITOR",
];

pub const ISS: &str = "analisa-kredit";
pub const AUD: &str = "analisa-kredit-spa";
pub const ACCESS_TTL: i64 = 300;
pub const REFRESH_TTL: i64 = 43_200;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub role: String,
    pub kode_kantor: String,
    pub kode_wilayah: Option<String>,
    pub username: String,
    pub must_change_password: bool,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
    pub role: String,
    pub kode_kantor: String,
    pub kode_wilayah: Option<String>,
    pub must_change_password: bool,
}

impl AuthUser {
    pub fn require_role(&self, roles: &[&str]) -> ApiResult<()> {
        if self.role == "ADMIN" || roles.contains(&self.role.as_str()) {
            Ok(())
        } else {
            Err(ApiError::forbidden("Anda tidak berhak melakukan aksi ini."))
        }
    }

    pub fn require_role_exact(&self, roles: &[&str]) -> ApiResult<()> {
        if roles.contains(&self.role.as_str()) {
            Ok(())
        } else {
            Err(ApiError::forbidden("Anda tidak berhak melakukan aksi ini."))
        }
    }

    pub fn can_see_office(&self, code: &str) -> bool {
        matches!(
            self.role.as_str(),
            "ADMIN" | "AUDITOR" | "DIREKTUR_BISNIS" | "DIREKTUR_UTAMA" | "KEPALA_WILAYAH"
        ) || code == self.kode_kantor
    }

    pub fn is_auditor(&self) -> bool {
        self.role == "AUDITOR"
    }
}

pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
}

pub fn verify(token: &str, secret: &[u8]) -> Result<Claims, jsonwebtoken::errors::Error> {
    let mut v = Validation::new(Algorithm::HS256);
    v.set_issuer(&[ISS]);
    v.set_audience(&[AUD]);
    decode::<Claims>(token, &DecodingKey::from_secret(secret), &v).map(|d| d.claims)
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer(&parts.headers).ok_or_else(ApiError::unauthorized)?;
        let c = verify(token, &state.cfg.jwt_secret).map_err(|_| ApiError::unauthorized())?;
        let id = Uuid::parse_str(&c.sub).map_err(|_| ApiError::unauthorized())?;
        Ok(AuthUser {
            id,
            username: c.username,
            role: c.role,
            kode_kantor: c.kode_kantor,
            kode_wilayah: c.kode_wilayah,
            must_change_password: c.must_change_password,
        })
    }
}

pub fn issue_access(secret: &[u8], u: &UserSummary) -> Result<String, ApiError> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        iss: ISS.into(),
        aud: AUD.into(),
        sub: u.id.to_string(),
        role: u.role.clone(),
        kode_kantor: u.kode_kantor.clone(),
        kode_wilayah: u.kode_wilayah.clone(),
        username: u.username.clone(),
        must_change_password: u.must_change_password,
        jti: Uuid::new_v4().to_string(),
        iat: now,
        exp: now + ACCESS_TTL,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret),
    )
    .map_err(|_| ApiError::internal("Gagal menerbitkan token."))
}
