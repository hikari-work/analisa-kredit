//! Query param structs and the shared parse helpers.

use super::*;

#[derive(Deserialize)]
pub(super) struct ProvinceQuery {
    pub(super) provinsi: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RegencyQuery {
    pub(super) kabupaten: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct VillageQuery {
    pub(super) kecamatan: Option<String>,
    pub(super) q: Option<String>,
    pub(super) limit: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct SearchQuery {
    pub(super) q: Option<String>,
    pub(super) limit: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct ReportQuery {
    pub(super) jenis: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct QQuery {
    pub(super) q: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct SectorQuery {
    pub(super) q: Option<String>,
    pub(super) limit: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct AuditQuery {
    pub(super) entitas: Option<String>,
    pub(super) entitas_id: Option<String>,
    pub(super) aktor: Option<String>,
    pub(super) dari: Option<String>,
    pub(super) sampai: Option<String>,
}

pub(super) fn required(value: Option<String>, field: &str) -> ApiResult<String> {
    match value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        Some(s) => Ok(s),
        None => Err(
            ApiError::validation(format!("Parameter {field} wajib diisi."))
                .field(field, "wajib diisi"),
        ),
    }
}

pub(super) fn optional(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(super) fn parse_date(value: Option<String>, field: &str) -> ApiResult<Option<NaiveDate>> {
    match optional(value) {
        None => Ok(None),
        Some(s) => NaiveDate::parse_from_str(&s, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| {
                ApiError::validation(format!("Parameter {field} harus YYYY-MM-DD."))
                    .field(field, "format tanggal salah")
            }),
    }
}
