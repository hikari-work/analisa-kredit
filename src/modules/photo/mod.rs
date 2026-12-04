//! Foto CRUD per entity (SPEC 05, FOT-1..FOT-4, AGN-12/13 aliases).

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, Page};
use crate::state::AppState;

mod group;
use self::group::*;
mod shapes;
use self::shapes::*;
mod file_kind;
use self::file_kind::*;
mod list;
use self::list::*;
mod upload;
use self::upload::*;
mod handlers;
use self::handlers::*;
mod collateral_aliases;
use self::collateral_aliases::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/foto", get(list_photo).post(upload_photo))
        .route(
            "/api/v1/foto/kesimpulan",
            get(get_conclusion).put(put_conclusion),
        )
        .route(
            "/api/v1/foto/{id}",
            axum::routing::patch(patch_photo).delete(delete_photo),
        )
        .route("/api/v1/foto/{id}/file", get(file_photo))
        .route(
            "/api/v1/agunan/{id_agunan}/foto",
            get(collateral_list_photo).post(collateral_upload_photo),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_supported_magic_bytes() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]), Some(FileKind::Jpeg));
        assert_eq!(
            sniff(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some(FileKind::Png)
        );
        assert_eq!(sniff(b"%PDF-1.7"), Some(FileKind::Pdf));
        assert_eq!(sniff(b"GIF89a"), None);
        assert_eq!(sniff(b""), None);
        assert_eq!(sniff(&[0xFF, 0xD8]), None);
        assert_eq!(FileKind::Jpeg.mime(), "image/jpeg");
        assert_eq!(FileKind::Png.ext(), "png");
    }

    fn group(
        entity: &str,
        category: &str,
        kind: Option<i16>,
        credit_id: Option<&str>,
        eid: &str,
    ) -> Group {
        Group {
            entitas: entity.into(),
            entitas_id: eid.into(),
            kategori: category.into(),
            jenis_usaha: kind,
            id_kredit: credit_id.map(str::to_owned),
        }
    }

    #[test]
    fn shape_rules_match_db_check() {
        assert!(check_shape(&group("DEBITUR", "RUMAH", None, None, "123")).is_ok());
        assert!(check_shape(&group("DEBITUR", "USAHA", Some(3), None, "123")).is_ok());
        assert!(check_shape(&group("KREDIT", "SURVEI", None, Some("456"), "456")).is_ok());
        assert!(check_shape(&group("AGUNAN", "AGUNAN", None, None, "AGN-1")).is_ok());

        assert!(check_shape(&group("DEBITUR", "RUMAH", Some(1), None, "123")).is_err());
        assert!(check_shape(&group("DEBITUR", "RUMAH", None, Some("456"), "123")).is_err());
        assert!(check_shape(&group("DEBITUR", "USAHA", None, None, "123")).is_err());
        assert!(check_shape(&group("DEBITUR", "USAHA", Some(11), None, "123")).is_err());
        assert!(check_shape(&group("KREDIT", "REALISASI", None, Some("999"), "456")).is_err());
        assert!(check_shape(&group("KREDIT", "REALISASI", None, None, "456")).is_err());
        assert!(check_shape(&group("DEBITUR", "AGUNAN", None, None, "AGN-1")).is_err());
        assert!(check_shape(&group("DEBITUR", "FOTO", None, None, "123")).is_err());
    }

    #[test]
    fn normalize_derives_credit_id_for_survey() {
        let q = GroupQuery {
            entitas: Some("KREDIT".into()),
            entitas_id: Some("12345678901234567".into()),
            kategori: Some("SURVEI".into()),
            ..Default::default()
        };
        let g = normalize_group(&q).unwrap();
        assert_eq!(g.id_kredit.as_deref(), Some("12345678901234567"));
    }
}
