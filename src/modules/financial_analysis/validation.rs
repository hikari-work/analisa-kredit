//! Validation shorthands and header locking.

use super::*;

pub(super) fn cif_valid(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn required_text(v: Option<String>, field: &str) -> ApiResult<String> {
    v.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiError::validation(format!("{field} wajib diisi.")).field(field, "wajib diisi")
        })
}

pub(super) fn required_money(v: Option<Decimal>, field: &str) -> ApiResult<Decimal> {
    v.ok_or_else(|| {
        ApiError::validation(format!("{field} wajib diisi.")).field(field, "wajib diisi")
    })
}

pub(super) fn reject_negative(v: Decimal, field: &str) -> ApiResult<()> {
    if v < Decimal::ZERO {
        Err(ApiError::unprocessable("Nilai tidak boleh negatif.")
            .field(field, "tidak boleh negatif"))
    } else {
        Ok(())
    }
}

pub(super) async fn lock_header(tx: &mut sqlx::PgConnection, id: i64) -> ApiResult<String> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT status FROM analisa_keuangan
          WHERE id=$1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    match row {
        None => Err(ApiError::not_found("Analisa keuangan tidak ditemukan.")),
        Some((status,)) => Ok(status),
    }
}

pub(super) fn ensure_draft(status: &str) -> ApiResult<()> {
    if status == "FINAL" {
        return Err(ApiError::conflict(
            "Analisa berstatus FINAL, kembalikan ke DRAFT untuk mengubah data.",
        ));
    }
    Ok(())
}
