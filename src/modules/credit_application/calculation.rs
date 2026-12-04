//! PRM-12/13/14.

use super::*;

pub(super) fn query_money(v: Option<String>, field: &str) -> ApiResult<Decimal> {
    let s = v
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad(field, "wajib diisi"))?;
    Decimal::from_str(&s).map_err(|_| bad(field, "harus berupa angka"))
}

pub(super) fn query_int(v: Option<String>, field: &str) -> ApiResult<i32> {
    let s = v
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad(field, "wajib diisi"))?;
    s.parse::<i32>()
        .map_err(|_| bad(field, "harus bilangan bulat"))
}

#[derive(Deserialize)]
pub(super) struct ProvQuery {
    pub(super) plafon: Option<String>,
    pub(super) provisi: Option<String>,
}

pub(super) async fn calculate_provision(
    _user: AuthUser,
    Query(q): Query<ProvQuery>,
) -> ApiResult<Json<Value>> {
    let credit_limit = query_money(q.plafon, "plafon")?;
    let provision = query_money(q.provisi, "provisi")?;
    if !money_ok(credit_limit) {
        return Err(bad("plafon", "tidak boleh negatif"));
    }
    if provision < Decimal::ZERO || provision > PERCENT_MAX {
        return Err(bad("provisi", "harus 0..99.9999"));
    }
    let amount = compute_provision(credit_limit, provision);
    Ok(Json(
        json!({"nominal_provisi": amount.to_f64().unwrap_or(0.0)}),
    ))
}

#[derive(Deserialize)]
pub(super) struct InstallmentQuery {
    pub(super) plafon: Option<String>,
    pub(super) jangka_waktu: Option<String>,
    pub(super) suku_bunga: Option<String>,
    pub(super) sistem_angsuran: Option<String>,
}

#[derive(Serialize)]
pub(super) struct InstallmentResponse {
    #[serde(serialize_with = "dec")]
    pub(super) angsuran_bunga: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) angsuran_pokok: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) jumlah_angsuran: Decimal,
    pub(super) sistem_angsuran: String,
}

pub(super) async fn calculate_installment(
    _user: AuthUser,
    Query(q): Query<InstallmentQuery>,
) -> ApiResult<Json<InstallmentResponse>> {
    let credit_limit = query_money(q.plafon, "plafon")?;
    let term = query_int(q.jangka_waktu, "jangka_waktu")?;
    let interest_rate = query_money(q.suku_bunga, "suku_bunga")?;
    let system =
        optional(q.sistem_angsuran).ok_or_else(|| bad("sistem_angsuran", "wajib diisi"))?;

    if !money_ok(credit_limit) {
        return Err(bad("plafon", "tidak boleh negatif"));
    }
    if !(1..=600).contains(&term) {
        return Err(bad("jangka_waktu", "harus 1..600"));
    }
    if interest_rate < Decimal::ZERO || interest_rate > PERCENT_MAX {
        return Err(bad("suku_bunga", "harus 0..99.9999"));
    }
    if !matches!(
        system.as_str(),
        "anuitas" | "bt" | "efektif" | "flat" | "rc"
    ) {
        return Err(bad("sistem_angsuran", "tidak dikenal"));
    }

    let a = compute_installment(credit_limit, term, interest_rate, &system);
    Ok(Json(InstallmentResponse {
        angsuran_bunga: a.angsuran_bunga,
        angsuran_pokok: a.angsuran_pokok,
        jumlah_angsuran: a.jumlah_angsuran,
        sistem_angsuran: system,
    }))
}

#[derive(Deserialize)]
pub(super) struct DueDateQuery {
    pub(super) realisasi: Option<String>,
    pub(super) jangka_waktu: Option<String>,
}

pub(super) async fn calculate_due_date(
    _user: AuthUser,
    Query(q): Query<DueDateQuery>,
) -> ApiResult<Json<Value>> {
    let disbursement = q
        .realisasi
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("realisasi", "wajib diisi"))?;
    let disbursement = NaiveDate::parse_from_str(&disbursement, "%Y-%m-%d")
        .map_err(|_| bad("realisasi", "harus YYYY-MM-DD"))?;
    let term = query_int(q.jangka_waktu, "jangka_waktu")?;
    if !(1..=600).contains(&term) {
        return Err(bad("jangka_waktu", "harus 1..600"));
    }
    let due = due_date(disbursement, term);
    Ok(Json(
        json!({"jatuh_tempo": due.format("%Y-%m-%d").to_string()}),
    ))
}
