//! Reference lookups, audit log, and AO/unit directories (REF-1..REF-13, PRM-15/16).

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::pagination::{Items, LimitParams};
use crate::state::AppState;

mod region;
use self::region::*;
mod catalog;
use self::catalog::*;
mod directory;
use self::directory::*;
mod rows;
use self::rows::*;
mod params;
use self::params::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ref/wilayah/provinsi", get(province))
        .route("/api/v1/ref/wilayah/kabupaten", get(regency))
        .route("/api/v1/ref/wilayah/kecamatan", get(district))
        .route("/api/v1/ref/wilayah/desa", get(village))
        .route("/api/v1/ref/wilayah/search", get(region_search))
        .route("/api/v1/ref/laporan", get(report))
        .route("/api/v1/ref/kantor", get(office))
        .route("/api/v1/ref/ljk", get(ljk))
        .route("/api/v1/ref/sektor-ekonomi", get(economic_sector))
        .route("/api/v1/ref/bootstrap", get(bootstrap))
        .route("/api/v1/ref/ao", get(ao))
        .route("/api/v1/ref/unit", get(unit))
        .route("/api/v1/audit", get(audit_log))
        .route("/api/v1/ref/opsi/{domain}", get(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_whitelist_is_closed() {
        assert_eq!(DOMAINS.len(), 39);
        assert!(is_domain("agama"));
        assert!(is_domain("jenis_laporan"));
        assert!(!is_domain("kategori_debitur"));
        assert!(!is_domain(""));
    }
}
