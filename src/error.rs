use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Validation,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    Unprocessable,
    RateLimited,
    Internal,
}

impl Code {
    pub fn status(self) -> StatusCode {
        match self {
            Code::Validation => StatusCode::BAD_REQUEST,
            Code::Unauthorized => StatusCode::UNAUTHORIZED,
            Code::Forbidden => StatusCode::FORBIDDEN,
            Code::NotFound => StatusCode::NOT_FOUND,
            Code::Conflict => StatusCode::CONFLICT,
            Code::Unprocessable => StatusCode::UNPROCESSABLE_ENTITY,
            Code::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Code::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Code::Validation => "VALIDATION_ERROR",
            Code::Unauthorized => "UNAUTHORIZED",
            Code::Forbidden => "FORBIDDEN",
            Code::NotFound => "NOT_FOUND",
            Code::Conflict => "CONFLICT",
            Code::Unprocessable => "UNPROCESSABLE",
            Code::RateLimited => "RATE_LIMITED",
            Code::Internal => "INTERNAL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ApiError {
    pub code: Code,
    pub message: String,
    pub fields: Option<Map<String, Value>>,
}

impl ApiError {
    pub fn new(code: Code, msg: impl Into<String>) -> Self {
        Self {
            code,
            message: msg.into(),
            fields: None,
        }
    }
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::new(Code::Validation, msg)
    }
    pub fn unauthorized() -> Self {
        Self::new(Code::Unauthorized, "Sesi tidak valid atau kedaluwarsa.")
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::new(Code::Forbidden, msg)
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(Code::NotFound, msg)
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::new(Code::Conflict, msg)
    }
    pub fn unprocessable(msg: impl Into<String>) -> Self {
        Self::new(Code::Unprocessable, msg)
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(Code::Internal, msg)
    }
    pub fn field(mut self, name: &str, msg: impl Into<String>) -> Self {
        self.fields
            .get_or_insert_with(Map::new)
            .insert(name.to_string(), json!(msg.into()));
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut err = Map::new();
        err.insert("code".into(), json!(self.code.name()));
        err.insert("message".into(), json!(self.message));
        if let Some(f) = self.fields {
            err.insert("fields".into(), Value::Object(f));
        }
        (self.code.status(), Json(json!({ "error": err }))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => ApiError::not_found("Data tidak ditemukan."),
            sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
                ApiError::conflict("Data sudah ada.")
            }
            sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => {
                ApiError::unprocessable("Data masih direferensikan.")
            }
            sqlx::Error::Database(db) if db.code().as_deref() == Some("23514") => {
                ApiError::unprocessable("Aturan bisnis tidak terpenuhi.")
            }
            _ => {
                tracing::error!(error = %e, "database error");
                ApiError::internal("Kesalahan server.")
            }
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        tracing::error!(error = %e, "io error");
        ApiError::internal("Kesalahan server.")
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
