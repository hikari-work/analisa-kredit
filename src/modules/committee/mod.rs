//! Loan committee (komite) module. SPEC/API.md §3.14, LCM-1..LCM-8.

use std::collections::HashSet;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::PageParams;
use crate::state::AppState;

mod file_helpers;
mod list;
mod roles;
use self::list::*;
mod detail;
use self::detail::*;
mod disposition;
use self::disposition::*;
mod decision;
use self::decision::*;
mod document_upload;
use self::document_upload::*;
mod document_patch;
use self::document_patch::*;
mod document_delete;
use self::document_delete::*;
mod document_download;
use self::document_download::*;

// Pure helpers and DTOs re-exported for the crate's integration tests.
pub use self::decision::DecisionBody;
pub use self::detail::{CollateralRow, collateral_description};
pub use self::disposition::DispositionBody;
pub use self::document_delete::can_delete_document;
pub use self::document_patch::PatchDocumentBody;
pub use self::document_upload::{MAX_BYTES, MAX_FILES};
pub use self::file_helpers::{Kind, content_disposition, safe_file_name, sha256_hex, sniff};
pub use self::list::ListQuery;
pub use self::roles::{
    can_decide, can_see, decision_label, division_label, f64v, parse_body, position_of,
    quality_code, role_can_write_division, role_for_authority, role_label, sees_all,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/komite", get(list_committee))
        .route("/api/v1/komite/{id_kredit}", get(committee_detail))
        .route(
            "/api/v1/komite/{id_kredit}/disposisi",
            post(create_disposition),
        )
        .route("/api/v1/komite/{id_kredit}/putusan", post(create_decision))
        .route("/api/v1/komite/{id_kredit}/berkas", post(upload_document))
        .route(
            "/api/v1/komite/{id_kredit}/berkas/{id}",
            get(get_document)
                .patch(patch_document)
                .delete(delete_document),
        )
}
