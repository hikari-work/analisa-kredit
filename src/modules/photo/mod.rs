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
pub use self::group::*;
mod shapes;
pub use self::shapes::*;
mod file_kind;
pub use self::file_kind::*;
mod list;
use self::list::*;
mod upload;
pub use self::upload::*;
mod handlers;
pub use self::handlers::*;
mod collateral_aliases;
pub use self::collateral_aliases::*;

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
