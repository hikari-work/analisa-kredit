//! Schedule calculator: anuitas, flat, and declining-balance systems.

use super::*;

pub fn compute_schedule(input: &Input) -> Schedule {
    let mut j = Schedule {
        jumlah_kredit: money::round_rupiah_up(input.jumlah),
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

pub fn schedule_rows(input: &Input) -> Vec<Row> {
    let n = input.jangka;
    let p = money::round_rupiah_up(input.jumlah);
    let r = input.suku / Decimal::from(1200);
    let mut rows = Vec::with_capacity(n as usize);
    let mut balance = p;

    match input.sistem.as_str() {
        "anuitas" => {
            // The level payment must at least cover the first-period interest; rounding must never invert them.
            let installment = money::round_rupiah_up(annuity_installment_exact(p, r, n))
                .max(interest_up(p, input));
            for m in 1..=n {
                let interest = interest_up(balance, input);
                let principal = if m < n {
                    // Clamp so independent rounding can never drive the balance negative.
                    (installment - interest).min(balance)
                } else {
                    balance
                };
                balance -= principal;
                rows.push(row(m, input, principal, interest, balance));
            }
        }
        "flat" => {
            let constant_principal = monthly_principal(p, n);
            let constant_interest = interest_up(p, input);
            for m in 1..=n {
                let principal = if m < n { constant_principal } else { balance };
                balance -= principal;
                rows.push(row(m, input, principal, constant_interest, balance));
            }
        }
        _ => {
            let constant_principal = monthly_principal(p, n);
            for m in 1..=n {
                let interest = interest_up(balance, input);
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

fn interest_up(balance: Decimal, input: &Input) -> Decimal {
    // Multiply before dividing: dividing `suku` by 1200 first rounds the rate,
    // which can push an exact integer interest just above the integer and make
    // the ceiling add a spurious rupiah.
    money::round_rupiah_up(balance * input.suku / Decimal::from(1200))
}

pub fn monthly_principal(p: Decimal, n: i32) -> Decimal {
    let rounded = money::round_rp(p / Decimal::from(n));
    if rounded * Decimal::from(n - 1) > p {
        (p / Decimal::from(n) / Decimal::from(100)).floor() * Decimal::from(100)
    } else {
        rounded
    }
}

pub fn annuity_installment(p: Decimal, r: Decimal, n: i32) -> Decimal {
    annuity_installment_exact(p, r, n).round_dp(2)
}

fn annuity_installment_exact(p: Decimal, r: Decimal, n: i32) -> Decimal {
    if r.is_zero() {
        return p / Decimal::from(n);
    }
    let step = Decimal::ONE / (Decimal::ONE + r);
    let mut disc = Decimal::ONE;
    for _ in 0..n {
        disc *= step;
    }
    p * r / (Decimal::ONE - disc)
}
