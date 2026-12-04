//! Input parsing.

use super::*;

pub(super) const SYSTEM: [&str; 5] = ["anuitas", "bt", "efektif", "flat", "rc"];

pub(super) struct Input {
    pub(super) jumlah: Decimal,
    pub(super) jangka: i32,
    pub(super) suku: Decimal,
    pub(super) sistem: String,
    pub(super) tanggal: NaiveDate,
}

#[derive(Default, Deserialize)]
pub(super) struct RawQuery {
    pub(super) jumlah_kredit: Option<String>,
    pub(super) jangka_waktu: Option<String>,
    pub(super) suku_bunga: Option<String>,
    pub(super) sistem_angsuran: Option<String>,
    pub(super) tanggal_realisasi: Option<String>,
}

pub(super) fn raw_from_body(v: Value) -> RawQuery {
    let Value::Object(m) = v else {
        return RawQuery::default();
    };
    let s = |k: &str| {
        m.get(k).map(|v| match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Null => String::new(),
            _ => "!".to_string(),
        })
    };
    RawQuery {
        jumlah_kredit: s("jumlah_kredit"),
        jangka_waktu: s("jangka_waktu"),
        suku_bunga: s("suku_bunga"),
        sistem_angsuran: s("sistem_angsuran"),
        tanggal_realisasi: s("tanggal_realisasi"),
    }
}

pub(super) fn dec_req(
    v: Option<String>,
    field: &'static str,
    required: &'static str,
    invalid: &'static str,
) -> ApiResult<Decimal> {
    let s = v
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::validation(required).field(field, required))?;
    s.parse::<Decimal>()
        .map_err(|_| ApiError::validation(invalid).field(field, invalid))
}

pub(super) fn int_req(
    v: Option<String>,
    field: &'static str,
    required: &'static str,
    invalid: &'static str,
) -> ApiResult<i32> {
    let s = v
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::validation(required).field(field, required))?;
    s.parse::<i32>()
        .map_err(|_| ApiError::validation(invalid).field(field, invalid))
}

pub(super) fn text_req(
    v: Option<String>,
    field: &'static str,
    required: &'static str,
) -> ApiResult<String> {
    v.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::validation(required).field(field, required))
}

pub(super) fn parse_input(raw: RawQuery) -> ApiResult<Input> {
    let amount = dec_req(
        raw.jumlah_kredit,
        "jumlah_kredit",
        "Jumlah pinjaman wajib diisi.",
        "Jumlah pinjaman tidak valid.",
    )?
    .round_dp(2);
    if amount <= Decimal::ZERO || amount > Decimal::new(99_999_999_999_999, 2) {
        return Err(ApiError::validation("Jumlah pinjaman tidak valid.")
            .field("jumlah_kredit", "Jumlah pinjaman tidak valid."));
    }

    let term = int_req(
        raw.jangka_waktu,
        "jangka_waktu",
        "Jangka waktu wajib diisi.",
        "Jangka waktu tidak valid.",
    )?;
    if !(1..=600).contains(&term) {
        return Err(ApiError::validation("Jangka waktu tidak valid.")
            .field("jangka_waktu", "Jangka waktu tidak valid."));
    }

    let rate = dec_req(
        raw.suku_bunga,
        "suku_bunga",
        "Bunga per tahun wajib diisi.",
        "Bunga per tahun tidak valid.",
    )?;
    if rate < Decimal::ZERO || rate > Decimal::new(9_999, 2) {
        return Err(ApiError::validation("Bunga per tahun tidak valid.")
            .field("suku_bunga", "Bunga per tahun tidak valid."));
    }

    let system = text_req(
        raw.sistem_angsuran,
        "sistem_angsuran",
        "Sistem angsuran wajib diisi.",
    )?
    .to_ascii_lowercase();
    if !SYSTEM.contains(&system.as_str()) {
        return Err(ApiError::validation("Sistem angsuran tidak valid.")
            .field("sistem_angsuran", "Sistem angsuran tidak valid."));
    }

    let date_text = text_req(
        raw.tanggal_realisasi,
        "tanggal_realisasi",
        "Tgl. Realisasi wajib diisi.",
    )?;
    let invalid_date = || {
        ApiError::validation("Tgl. Realisasi tidak valid.")
            .field("tanggal_realisasi", "Tgl. Realisasi tidak valid.")
    };
    let date = NaiveDate::parse_from_str(&date_text, "%Y-%m-%d").map_err(|_| invalid_date())?;
    let min = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
    let max = NaiveDate::from_ymd_opt(2100, 12, 31).unwrap();
    if date < min || date > max {
        return Err(invalid_date());
    }

    Ok(Input {
        jumlah: amount,
        jangka: term,
        suku: rate,
        sistem: system,
        tanggal: date,
    })
}
