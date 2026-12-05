use chrono::{Datelike, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::error::{ApiError, ApiResult};

pub const MAX_MONEY: i64 = 9_999_999_999_999_999;

pub fn parse_rupiah(input: &str) -> ApiResult<Decimal> {
    let cleaned: String = input
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    if cleaned.is_empty() || cleaned == "-" {
        return Err(ApiError::validation("Nominal tidak valid."));
    }
    let v: i64 = cleaned
        .parse()
        .map_err(|_| ApiError::validation("Nominal di luar batas."))?;
    // unsigned_abs avoids the i64::MIN overflow panic that abs() has in debug builds.
    if v.unsigned_abs() > MAX_MONEY as u64 {
        return Err(ApiError::validation("Nominal di luar batas."));
    }
    Ok(Decimal::from(v).round_dp(2))
}

pub fn parse_percent(input: &str) -> ApiResult<Decimal> {
    let v: Decimal = input
        .parse()
        .map_err(|_| ApiError::validation("Persen tidak valid."))?;
    if v < Decimal::ZERO {
        return Err(ApiError::validation("Persen tidak boleh negatif."));
    }
    Ok(v.round_dp(4))
}

pub fn round_rp(v: Decimal) -> Decimal {
    (v / Decimal::from(100)).round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        * Decimal::from(100)
}

/// Round a money amount up to the next whole rupiah.
pub fn round_rupiah_up(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(0, RoundingStrategy::ToPositiveInfinity)
}

pub fn compute_provision(limit: Decimal, percent: Decimal) -> Decimal {
    (limit * percent / Decimal::from(100))
        .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

pub struct Installment {
    pub angsuran_bunga: Decimal,
    pub angsuran_pokok: Decimal,
    pub jumlah_angsuran: Decimal,
}

pub fn compute_installment(
    limit: Decimal,
    term: i32,
    annual_interest_rate: Decimal,
    system: &str,
) -> Installment {
    let n = Decimal::from(term.max(1));
    let monthly_interest = annual_interest_rate / Decimal::from(1200);
    match system {
        "flat" => {
            let principal = round_rp(limit / n);
            let interest = round_rp(limit * monthly_interest);
            Installment {
                angsuran_bunga: interest,
                angsuran_pokok: principal,
                jumlah_angsuran: principal + interest,
            }
        }
        "anuitas" => {
            let r = monthly_interest;
            let growth = Decimal::ONE + r;
            let mut factor = Decimal::ONE;
            for _ in 0..term.max(0) {
                factor *= growth;
            }
            let a = if r.is_zero() {
                limit / n
            } else {
                limit * r * factor / (factor - Decimal::ONE)
            };
            let first_interest = limit * r;
            Installment {
                angsuran_bunga: first_interest.round_dp(2),
                angsuran_pokok: (a - first_interest).round_dp(2),
                jumlah_angsuran: a.round_dp(2),
            }
        }
        _ => {
            let principal = round_rp(limit / n);
            let interest = round_rp(limit * monthly_interest);
            Installment {
                angsuran_bunga: interest,
                angsuran_pokok: principal,
                jumlah_angsuran: principal + interest,
            }
        }
    }
}

pub fn add_months(d: NaiveDate, months: i32) -> Option<NaiveDate> {
    let total = d.month0() as i32 + months;
    let year = d.year() + total / 12;
    let month = (total % 12) as u32 + 1;
    let day = d.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 30,
    }
}

pub fn due_date(disbursement: NaiveDate, term: i32) -> NaiveDate {
    add_months(disbursement, term).unwrap_or(disbursement)
}
