//! Pendamping and penjamin parsing plus the role gates.

use super::*;

pub(super) const READ_ROLES: [&str; 8] = [
    "AO",
    "ANALIS",
    "KOMITE",
    "KEPALA_CABANG",
    "KEPALA_WILAYAH",
    "DIREKTUR_BISNIS",
    "DIREKTUR_UTAMA",
    "AUDITOR",
];
pub(super) const WRITE_ROLES: [&str; 1] = ["AO"];

pub(super) fn bad(field: &str, msg: &str) -> ApiError {
    ApiError::validation(format!("{field} {msg}.")).field(field, msg)
}

pub(super) fn valid_cif(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn text(v: Value, field: &str) -> ApiResult<String> {
    match v {
        Value::String(s) => Ok(s.trim().to_string()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(bad(field, "harus berupa teks")),
    }
}

pub(super) fn req_text(v: Value, field: &str) -> ApiResult<String> {
    let s = text(v, field)?;
    if s.is_empty() {
        return Err(bad(field, "wajib diisi"));
    }
    Ok(s)
}

pub(super) fn take(m: &mut Map<String, Value>, field: &str) -> ApiResult<Value> {
    m.remove(field).ok_or_else(|| bad(field, "wajib diisi"))
}

pub(super) async fn ensure_debitur(st: &AppState, cif: &str) -> ApiResult<()> {
    let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur WHERE cif=$1")
        .bind(cif)
        .fetch_optional(&st.pool)
        .await?;
    row.map(|_| ())
        .ok_or_else(|| ApiError::not_found("Debitur tidak ditemukan."))
}

pub(super) async fn ensure_credit(st: &AppState, id_kredit: &str) -> ApiResult<()> {
    let row: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL")
            .bind(id_kredit)
            .fetch_optional(&st.pool)
            .await?;
    row.map(|_| ())
        .ok_or_else(|| ApiError::not_found("Permohonan tidak ditemukan."))
}

pub(super) struct PendampingData {
    pub(super) debitur_cif: String,
    pub(super) pendamping_cif: String,
}

pub(super) fn parse_pendamping(cif: &str, mut m: Map<String, Value>) -> ApiResult<PendampingData> {
    if !valid_cif(cif) {
        return Err(bad("cif", "harus 16 digit"));
    }
    let pendamping_cif = req_text(take(&mut m, "pendamping_cif")?, "pendamping_cif")?;
    if !valid_cif(&pendamping_cif) {
        return Err(bad("pendamping_cif", "harus 16 digit"));
    }
    if pendamping_cif == cif {
        return Err(bad("pendamping_cif", "tidak boleh sama dengan cif pemohon"));
    }
    Ok(PendampingData {
        debitur_cif: cif.to_string(),
        pendamping_cif,
    })
}

pub(super) struct PenjaminData {
    pub(super) id_kredit: String,
    pub(super) cif_penjamin: String,
    pub(super) nilai_jaminan: Decimal,
}

pub(super) fn parse_penjamin(
    id_kredit: &str,
    mut m: Map<String, Value>,
) -> ApiResult<PenjaminData> {
    if id_kredit.trim().is_empty() {
        return Err(bad("id_kredit", "wajib diisi"));
    }
    let cif_penjamin = req_text(take(&mut m, "cif_penjamin")?, "cif_penjamin")?;
    if !valid_cif(&cif_penjamin) {
        return Err(bad("cif_penjamin", "harus 16 digit"));
    }
    let nilai_jaminan = match m.remove("nilai_jaminan") {
        Some(Value::Null) | None => Decimal::ZERO,
        Some(Value::Number(n)) => Decimal::from_str(&n.to_string())
            .map_err(|_| bad("nilai_jaminan", "harus berupa angka"))?,
        Some(Value::String(s)) => {
            Decimal::from_str(s.trim()).map_err(|_| bad("nilai_jaminan", "harus berupa angka"))?
        }
        _ => return Err(bad("nilai_jaminan", "harus berupa angka")),
    };
    if nilai_jaminan < Decimal::ZERO {
        return Err(bad("nilai_jaminan", "tidak boleh negatif"));
    }
    Ok(PenjaminData {
        id_kredit: id_kredit.to_string(),
        cif_penjamin,
        nilai_jaminan,
    })
}
