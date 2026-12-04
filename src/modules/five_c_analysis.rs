//! Analisa 5C (SPEC 07, API §3.9 A5C-1..A5C-3).
//!
//! One row per debitur keyed by `cif`. PUT is an upsert; each write appends one
//! `audit_log` row holding the before/after snapshot inside the same transaction.

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

const NARRATIVE_MAX: usize = 10_000;
const REQUIREMENT_MAX: usize = 5_000;
const RECOMMENDATION: [&str; 3] = ["LAYAK", "LAYAK_DENGAN_SYARAT", "TIDAK_LAYAK"];

const COLS: &str = "cif, id_kredit, profile, watak, kemampuan, modal, agunan, \
     kondisi_keuangan, skor_watak, skor_kemampuan, skor_modal, skor_agunan, \
     skor_kondisi, skor_total, rekomendasi, syarat, catatan, created_by, \
     updated_by, created_at, updated_at";

fn cif_valid(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit())
}

fn required_cif(cif: &str) -> ApiResult<()> {
    if cif_valid(cif) {
        Ok(())
    } else {
        Err(ApiError::validation("cif harus 16 digit.").field("cif", "harus 16 digit"))
    }
}

fn validate_narrative(v: Option<&str>, field: &str) -> ApiResult<String> {
    let s = v.map(str::trim).unwrap_or("");
    if s.is_empty() {
        return Err(
            ApiError::validation(format!("{field} wajib diisi.")).field(field, "wajib diisi")
        );
    }
    if s.chars().count() > NARRATIVE_MAX {
        return Err(
            ApiError::validation(format!("{field} maksimal 10000 karakter."))
                .field(field, "maksimal 10000 karakter"),
        );
    }
    Ok(s.to_string())
}

fn validate_optional(v: Option<String>, field: &str, max: usize) -> ApiResult<Option<String>> {
    let s = v.map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
    match s {
        Some(s) if s.chars().count() > max => Err(ApiError::validation(format!(
            "{field} maksimal {max} karakter."
        ))
        .field(field, format!("maksimal {max} karakter"))),
        other => Ok(other),
    }
}

fn validate_score(v: Option<i16>, field: &str) -> ApiResult<Option<i16>> {
    match v {
        Some(n) if !(1..=5).contains(&n) => {
            Err(ApiError::validation(format!("{field} harus 1..5.")).field(field, "harus 1..5"))
        }
        other => Ok(other),
    }
}

fn compute_total_score(
    character: Option<i16>,
    capability: Option<i16>,
    capital: Option<i16>,
    collateral: Option<i16>,
    condition: Option<i16>,
) -> Option<Decimal> {
    let (w, k, m, a, c) = (character?, capability?, capital?, collateral?, condition?);
    Some(
        (Decimal::new(30, 2) * Decimal::from(w as i32)
            + Decimal::new(25, 2) * Decimal::from(k as i32)
            + Decimal::new(15, 2) * Decimal::from(m as i32)
            + Decimal::new(20, 2) * Decimal::from(a as i32)
            + Decimal::new(10, 2) * Decimal::from(c as i32))
        .round_dp(2),
    )
}

fn ser_score_opt<S: serde::Serializer>(v: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
    use rust_decimal::prelude::ToPrimitive;
    match v.as_ref().and_then(|d| d.to_f64()) {
        Some(f) => s.serialize_some(&f),
        None => s.serialize_none(),
    }
}

#[derive(sqlx::FromRow, Serialize)]
struct FiveCAnalysisRow {
    cif: String,
    id_kredit: Option<String>,
    profile: String,
    watak: String,
    kemampuan: String,
    modal: String,
    agunan: String,
    kondisi_keuangan: String,
    skor_watak: Option<i16>,
    skor_kemampuan: Option<i16>,
    skor_modal: Option<i16>,
    skor_agunan: Option<i16>,
    skor_kondisi: Option<i16>,
    #[serde(serialize_with = "ser_score_opt")]
    skor_total: Option<Decimal>,
    rekomendasi: Option<String>,
    syarat: Option<String>,
    catatan: Option<String>,
    created_by: Uuid,
    updated_by: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutBody {
    id_kredit: Option<String>,
    profile: Option<String>,
    watak: Option<String>,
    kemampuan: Option<String>,
    modal: Option<String>,
    agunan: Option<String>,
    kondisi_keuangan: Option<String>,
    skor_watak: Option<i16>,
    skor_kemampuan: Option<i16>,
    skor_modal: Option<i16>,
    skor_agunan: Option<i16>,
    skor_kondisi: Option<i16>,
    rekomendasi: Option<String>,
    syarat: Option<String>,
    catatan: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
struct AuditItem {
    id: i64,
    aktor: String,
    aksi: String,
    created_at: DateTime<Utc>,
    perubahan: Option<Value>,
}

async fn get_one(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(cif): Path<String>,
) -> ApiResult<Json<FiveCAnalysisRow>> {
    required_cif(&cif)?;
    let row = sqlx::query_as::<_, FiveCAnalysisRow>(&format!(
        "SELECT {COLS} FROM analisa_5c WHERE cif=$1 AND deleted_at IS NULL"
    ))
    .bind(&cif)
    .fetch_optional(&st.pool)
    .await?;
    row.map(Json)
        .ok_or_else(|| ApiError::not_found("Analisa 5C belum dibuat"))
}

async fn put_one(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(cif): Path<String>,
    Json(raw): Json<Value>,
) -> ApiResult<Json<FiveCAnalysisRow>> {
    user.require_role(&["ANALIS"])?;
    required_cif(&cif)?;

    let body: PutBody = serde_json::from_value(raw).map_err(|e| {
        let msg = e.to_string();
        let field = msg
            .strip_prefix("unknown field `")
            .and_then(|rest| rest.split('`').next())
            .unwrap_or("body")
            .to_string();
        ApiError::validation("Body tidak valid.").field(&field, msg)
    })?;

    let profile = validate_narrative(body.profile.as_deref(), "profile")?;
    let character = validate_narrative(body.watak.as_deref(), "watak")?;
    let capability = validate_narrative(body.kemampuan.as_deref(), "kemampuan")?;
    let capital = validate_narrative(body.modal.as_deref(), "modal")?;
    let collateral = validate_narrative(body.agunan.as_deref(), "agunan")?;
    let financial_condition =
        validate_narrative(body.kondisi_keuangan.as_deref(), "kondisi_keuangan")?;

    let character_score = validate_score(body.skor_watak, "skor_watak")?;
    let capability_score = validate_score(body.skor_kemampuan, "skor_kemampuan")?;
    let capital_score = validate_score(body.skor_modal, "skor_modal")?;
    let collateral_score = validate_score(body.skor_agunan, "skor_agunan")?;
    let condition_score = validate_score(body.skor_kondisi, "skor_kondisi")?;
    let total_score = compute_total_score(
        character_score,
        capability_score,
        capital_score,
        collateral_score,
        condition_score,
    );

    let recommendation = match body
        .rekomendasi
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(s) if RECOMMENDATION.contains(&s.as_str()) => Some(s),
        Some(_) => {
            return Err(ApiError::validation("rekomendasi tidak valid.").field(
                "rekomendasi",
                "harus LAYAK, LAYAK_DENGAN_SYARAT, atau TIDAK_LAYAK",
            ));
        }
    };
    let requirement = validate_optional(body.syarat, "syarat", REQUIREMENT_MAX)?;
    let note = validate_optional(body.catatan, "catatan", REQUIREMENT_MAX)?;

    if recommendation.as_deref() == Some("LAYAK_DENGAN_SYARAT") && requirement.is_none() {
        return Err(ApiError::unprocessable(
            "Syarat wajib diisi untuk rekomendasi LAYAK_DENGAN_SYARAT.",
        )
        .field("syarat", "wajib diisi"));
    }

    let debtor: Option<(String,)> = sqlx::query_as("SELECT cif FROM debitur WHERE cif=$1")
        .bind(&cif)
        .fetch_optional(&st.pool)
        .await?;
    if debtor.is_none() {
        return Err(ApiError::not_found("Debitur tidak ditemukan."));
    }

    let credit_id = body
        .id_kredit
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(k) = &credit_id {
        let owner: Option<(String,)> = sqlx::query_as(
            "SELECT cif FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL",
        )
        .bind(k)
        .fetch_optional(&st.pool)
        .await?;
        match owner {
            None => {
                return Err(ApiError::validation("Permohonan kredit tidak ditemukan.")
                    .field("id_kredit", "tidak ditemukan"));
            }
            Some((c,)) if c != cif => {
                return Err(ApiError::validation("Kredit bukan milik debitur.")
                    .field("id_kredit", "bukan milik debitur"));
            }
            Some(_) => {}
        }
    }

    let mut tx = st.pool.begin().await?;

    let before: Option<Value> = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(a) FROM analisa_5c a WHERE cif=$1 AND deleted_at IS NULL",
    )
    .bind(&cif)
    .fetch_optional(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, FiveCAnalysisRow>(&format!(
        "INSERT INTO analisa_5c
             (cif, id_kredit, profile, watak, kemampuan, modal, agunan,
              kondisi_keuangan, skor_watak, skor_kemampuan, skor_modal,
              skor_agunan, skor_kondisi, skor_total, rekomendasi, syarat,
              catatan, created_by, updated_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$18)
         ON CONFLICT (cif) DO UPDATE SET
             id_kredit=EXCLUDED.id_kredit,
             profile=EXCLUDED.profile,
             watak=EXCLUDED.watak,
             kemampuan=EXCLUDED.kemampuan,
             modal=EXCLUDED.modal,
             agunan=EXCLUDED.agunan,
             kondisi_keuangan=EXCLUDED.kondisi_keuangan,
             skor_watak=EXCLUDED.skor_watak,
             skor_kemampuan=EXCLUDED.skor_kemampuan,
             skor_modal=EXCLUDED.skor_modal,
             skor_agunan=EXCLUDED.skor_agunan,
             skor_kondisi=EXCLUDED.skor_kondisi,
             skor_total=EXCLUDED.skor_total,
             rekomendasi=EXCLUDED.rekomendasi,
             syarat=EXCLUDED.syarat,
             catatan=EXCLUDED.catatan,
             updated_by=EXCLUDED.updated_by,
             deleted_at=NULL
         RETURNING {COLS}"
    ))
    .bind(&cif)
    .bind(&credit_id)
    .bind(&profile)
    .bind(&character)
    .bind(&capability)
    .bind(&capital)
    .bind(&collateral)
    .bind(&financial_condition)
    .bind(character_score)
    .bind(capability_score)
    .bind(capital_score)
    .bind(collateral_score)
    .bind(condition_score)
    .bind(total_score)
    .bind(&recommendation)
    .bind(&requirement)
    .bind(&note)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;

    let after = serde_json::to_value(&row).unwrap_or(Value::Null);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "analisa_5c",
        Some(&cif),
        Some(json!({"before": before, "after": after})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(row))
}

async fn history(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(cif): Path<String>,
    Query(params): Query<PageParams>,
) -> ApiResult<Json<List<AuditItem>>> {
    required_cif(&cif)?;
    let page = params.resolve()?;

    let exists: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur WHERE cif=$1")
        .bind(&cif)
        .fetch_optional(&st.pool)
        .await?;
    if exists.is_none() {
        return Err(ApiError::not_found("Debitur tidak ditemukan."));
    }

    let total: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM audit_log WHERE entitas='analisa_5c' AND entitas_id=$1",
    )
    .bind(&cif)
    .fetch_one(&st.pool)
    .await?;

    let items = sqlx::query_as::<_, AuditItem>(
        "SELECT id, aktor, aksi, created_at, perubahan
           FROM audit_log
          WHERE entitas='analisa_5c' AND entitas_id=$1
          ORDER BY id DESC
          LIMIT $2 OFFSET $3",
    )
    .bind(&cif)
    .bind(page.per_page)
    .bind(page.offset)
    .fetch_all(&st.pool)
    .await?;

    Ok(Json(List::new(items, total.0, &page)))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/analisa-5c/{cif}", get(get_one).put(put_one))
        .route("/api/v1/analisa-5c/{cif}/histori", get(history))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn total_score_weighted() {
        assert_eq!(
            compute_total_score(Some(4), Some(4), Some(3), Some(4), Some(3)),
            Some(d("3.75"))
        );
        assert_eq!(
            compute_total_score(Some(5), Some(5), Some(5), Some(5), Some(5)),
            Some(d("5.00"))
        );
        assert_eq!(
            compute_total_score(Some(1), Some(1), Some(1), Some(1), Some(1)),
            Some(d("1.00"))
        );
    }

    #[test]
    fn total_score_needs_all_five() {
        assert_eq!(
            compute_total_score(Some(4), None, Some(3), Some(4), Some(3)),
            None
        );
        assert_eq!(compute_total_score(None, None, None, None, None), None);
    }

    #[test]
    fn narrative_trimmed_and_bounded() {
        assert_eq!(validate_narrative(Some("  hi  "), "watak").unwrap(), "hi");
        assert!(validate_narrative(Some("   "), "watak").is_err());
        assert!(validate_narrative(None, "watak").is_err());
        let max = "a".repeat(NARRATIVE_MAX);
        assert!(validate_narrative(Some(max.as_str()), "watak").is_ok());
        let over = "a".repeat(NARRATIVE_MAX + 1);
        assert!(validate_narrative(Some(over.as_str()), "watak").is_err());
    }

    #[test]
    fn score_range_checked() {
        assert_eq!(validate_score(Some(1), "skor_watak").unwrap(), Some(1));
        assert_eq!(validate_score(None, "skor_watak").unwrap(), None);
        assert!(validate_score(Some(0), "skor_watak").is_err());
        assert!(validate_score(Some(6), "skor_watak").is_err());
    }
}
