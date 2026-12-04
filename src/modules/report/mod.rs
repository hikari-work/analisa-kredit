//! Report catalog + PDF rendering (SPEC 11, API §3.13 LAP-1..LAP-3).
//!
//! Shortcut: SPEC asks for a Typst template per report; until those exist this
//! module renders one pragmatic summary sheet with the built-in `pdf::Doc`.
//! Replace `build_doc` with the Typst pipeline when `templates/laporan/*.typ` land.

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pdf::Doc;
use crate::state::AppState;

mod catalog;
use self::catalog::*;
mod render;
use self::render::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/laporan/catalog", get(catalog))
        .route("/api/v1/laporan/render", post(render))
        .route("/api/v1/laporan/{kode}/pdf", get(pdf_alias))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Code;

    fn pb(field: &str) -> PageBreak {
        PageBreak {
            field: field.into(),
            label: field.into(),
            kind: "page_break".into(),
        }
    }

    #[test]
    fn kind_normalization_accepts_enum_and_legacy_id() {
        assert_eq!(normalize_kind("ANALISA"), Some(1));
        assert_eq!(normalize_kind(" legalitas "), Some(2));
        assert_eq!(normalize_kind("UJICOBA"), Some(9));
        assert_eq!(normalize_kind("1"), Some(1));
        assert_eq!(normalize_kind("9"), Some(9));
        assert_eq!(normalize_kind("3"), None);
        assert_eq!(normalize_kind(""), None);
    }

    #[test]
    fn page_break_selection_dedups_and_preserves_order() {
        let allowed = vec![pb("pb1"), pb("pb2"), pb("pb10")];
        let got =
            resolve_page_breaks(&["pb2".into(), "pb1".into(), "pb2".into()], &allowed).unwrap();
        assert_eq!(got, vec!["pb2", "pb1"]);
    }

    #[test]
    fn unknown_page_break_is_unprocessable() {
        let err = resolve_page_breaks(&["pb5".into()], &[pb("pb1")]).unwrap_err();
        assert_eq!(err.code, Code::Unprocessable);
    }

    #[test]
    fn more_than_29_page_breaks_is_unprocessable() {
        let allowed: Vec<PageBreak> = (1..=30).map(|n| pb(&format!("pb{n}"))).collect();
        let input: Vec<String> = allowed.iter().map(|p| p.field.clone()).collect();
        let err = resolve_page_breaks(&input, &allowed).unwrap_err();
        assert_eq!(err.code, Code::Unprocessable);
    }

    #[test]
    fn query_picks_only_pb_y_and_sorts_numerically() {
        let mut q = HashMap::new();
        q.insert("pb10".to_string(), "y".to_string());
        q.insert("pb2".to_string(), "N".to_string());
        q.insert("pb1".to_string(), "y".to_string());
        q.insert("jenis".to_string(), "y".to_string());
        q.insert("pb0".to_string(), "y".to_string());
        q.insert("pb100".to_string(), "y".to_string());
        assert_eq!(selected_from_query(&q), vec!["pb1", "pb10"]);
    }
}
