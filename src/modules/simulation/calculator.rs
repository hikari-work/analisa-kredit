//! Schedule calculator: anuitas, flat, and declining-balance systems.

use super::*;

pub(super) fn compute_schedule(input: &Input) -> Schedule {
    let mut j = Schedule {
        jumlah_kredit: input.jumlah,
        jangka_waktu: input.jangka,
        suku_bunga: input.suku,
        sistem_angsuran: input.sistem.clone(),
        tanggal_realisasi: input.tanggal,
        angsuran_per_bulan: None,
        total_bunga: Decimal::ZERO,
        total_pembayaran: Decimal::ZERO,
        hasil: schedule_rows(input),
    };
    summarize(input, &mut j);
    j
}

pub(super) fn summarize(input: &Input, j: &mut Schedule) {
    j.total_bunga = j.hasil.iter().map(|r| r.bunga).sum();
    j.total_pembayaran = j.hasil.iter().map(|r| r.total).sum();
    j.angsuran_per_bulan = match input.sistem.as_str() {
        "anuitas" => j.hasil.first().map(|r| r.total),
        "flat" => j.hasil.first().map(|r| r.pokok + r.bunga),
        _ => None,
    };
}

pub(super) fn schedule_rows(input: &Input) -> Vec<Row> {
    let n = input.jangka;
    let p = input.jumlah;
    let r = input.suku / Decimal::from(1200);
    let mut rows = Vec::with_capacity(n as usize);
    let mut balance = p;

    match input.sistem.as_str() {
        "anuitas" => {
            let a = annuity_installment(p, r, n);
            for m in 1..=n {
                let interest = (balance * r).round_dp(2);
                let principal = if m < n {
                    (a - interest).round_dp(2)
                } else {
                    balance
                };
                balance -= principal;
                rows.push(row(m, input, principal, interest, balance));
            }
        }
        "flat" => {
            let constant_principal = monthly_principal(p, n);
            let constant_interest = money::round_rp(p * r);
            for m in 1..=n {
                let principal = if m < n { constant_principal } else { balance };
                balance -= principal;
                rows.push(row(m, input, principal, constant_interest, balance));
            }
        }
        _ => {
            let constant_principal = monthly_principal(p, n);
            for m in 1..=n {
                let interest = (balance * r).round_dp(2);
                let principal = if m < n { constant_principal } else { balance };
                balance -= principal;
                rows.push(row(m, input, principal, interest, balance));
            }
        }
    }
    rows
}

pub(super) fn row(
    m: i32,
    input: &Input,
    principal: Decimal,
    interest: Decimal,
    balance: Decimal,
) -> Row {
    Row {
        no: m,
        tanggal: money::add_months(input.tanggal, m).unwrap_or(input.tanggal),
        pokok: principal,
        bunga: interest,
        total: principal + interest,
        saldo: balance,
    }
}

pub(super) fn monthly_principal(p: Decimal, n: i32) -> Decimal {
    let rounded = money::round_rp(p / Decimal::from(n));
    if rounded * Decimal::from(n - 1) > p {
        (p / Decimal::from(n) / Decimal::from(100)).floor() * Decimal::from(100)
    } else {
        rounded
    }
}

pub(super) fn annuity_installment(p: Decimal, r: Decimal, n: i32) -> Decimal {
    if r.is_zero() {
        return (p / Decimal::from(n)).round_dp(2);
    }
    let step = Decimal::ONE / (Decimal::ONE + r);
    let mut disc = Decimal::ONE;
    for _ in 0..n {
        disc *= step;
    }
    (p * r / (Decimal::ONE - disc)).round_dp(2)
}
