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

mod roles;
use self::roles::*;
mod file_helpers;
use self::file_helpers::*;
mod list;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_division_matrix() {
        assert!(role_can_write_division("AO", 1));
        assert!(role_can_write_division("KOMITE", 1));
        assert!(role_can_write_division("KEPALA_CABANG", 1));
        assert!(role_can_write_division("KEPALA_WILAYAH", 1));
        assert!(role_can_write_division("DIREKTUR_BISNIS", 1));
        assert!(role_can_write_division("DIREKTUR_UTAMA", 1));
        assert!(!role_can_write_division("ANALIS", 1));
        assert!(!role_can_write_division("ADMIN", 1));

        assert!(role_can_write_division("ANALIS", 2));
        assert!(!role_can_write_division("AO", 2));

        assert!(role_can_write_division("KOMITE", 3));
        assert!(!role_can_write_division("ANALIS", 3));

        assert!(role_can_write_division("KOMITE", 4));
        assert!(role_can_write_division("ADMIN", 4));
        assert!(!role_can_write_division("AO", 4));

        assert!(!role_can_write_division("ADMIN", 2));
        assert!(!role_can_write_division("AUDITOR", 1));
        assert!(!role_can_write_division("KOMITE", 9));
    }

    #[test]
    fn authority_role_matrix() {
        assert_eq!(role_for_authority(10), Some("KEPALA_CABANG"));
        assert_eq!(role_for_authority(20), Some("KEPALA_WILAYAH"));
        assert_eq!(role_for_authority(40), Some("DIREKTUR_BISNIS"));
        assert_eq!(role_for_authority(50), Some("DIREKTUR_UTAMA"));
        assert_eq!(role_for_authority(30), None);

        assert!(can_decide("KEPALA_CABANG", 10));
        assert!(!can_decide("KEPALA_CABANG", 20));
        assert!(can_decide("KEPALA_WILAYAH", 20));
        assert!(can_decide("DIREKTUR_BISNIS", 40));
        assert!(can_decide("DIREKTUR_UTAMA", 50));
        assert!(can_decide("ADMIN", 10));
        assert!(!can_decide("ANALIS", 10));
        assert!(!can_decide("AUDITOR", 50));
    }

    #[test]
    fn labels_and_sniff() {
        assert_eq!(division_label(9), "PEMUTUS");
        assert_eq!(decision_label(4), "Tidak Menyetujui");
        assert_eq!(role_label("AO"), "Account Officer");
        assert_eq!(sniff(b"%PDF-1.7"), Some(Kind::Pdf));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF]), Some(Kind::Jpeg));
        assert_eq!(sniff(b"GIF89a"), None);
    }
}
