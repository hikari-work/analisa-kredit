//! Argon2 hashing, verification, and the password policy.

use super::*;

pub fn hash_password(password: &str) -> ApiResult<String> {
    let mut salt_bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut salt_bytes);
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|_| ApiError::internal("Gagal memproses password."))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| ApiError::internal("Gagal memproses password."))
}

pub fn verify_password(password: &str, phc: &str) -> bool {
    PasswordHash::new(phc)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn dummy_hash() -> &'static str {
    "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$RdescudvJCsgt3ub+b+dWRWJTmaaJObG"
}

pub fn check_password_policy(password: &str, username: &str) -> ApiResult<()> {
    check_password_policy_for("password_baru", password, username)
}

/// Same policy as [`check_password_policy`], with the error field chosen by the caller.
pub fn check_password_policy_for(field: &str, password: &str, username: &str) -> ApiResult<()> {
    if password.len() < 10 || password.len() > 128 {
        return Err(ApiError::validation("Password minimal 10 karakter.")
            .field(field, "minimal 10 karakter"));
    }
    let has_letter = password.chars().any(|c| c.is_alphabetic());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !has_letter || !has_digit {
        return Err(
            ApiError::validation("Password harus memuat huruf dan angka.")
                .field(field, "harus memuat huruf dan angka"),
        );
    }
    if password.eq_ignore_ascii_case(username) {
        return Err(
            ApiError::validation("Password tidak boleh sama dengan username.")
                .field(field, "tidak boleh sama dengan username"),
        );
    }
    Ok(())
}
