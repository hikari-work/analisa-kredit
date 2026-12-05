//! Cross-domain helpers under `src/shared`: money, pdf, pagination, and audit.
//!
//! These tests replace the inline `#[cfg(test)]` blocks that used to live in
//! `money.rs` and `pdf.rs`, and extend them. Everything here is pure: no
//! Postgres, S3, network, clock, or sleeps. Money is `rust_decimal::Decimal`
//! end to end and every amount is asserted exactly.

mod common;

use axum::http::{HeaderMap, HeaderValue};
use chrono::NaiveDate;
use rust_decimal::Decimal;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::shared::audit::client_ip;
use analisa_kredit::shared::money::{
    MAX_MONEY, add_months, compute_installment, compute_provision, due_date, parse_percent,
    parse_rupiah, round_rp,
};
use analisa_kredit::shared::pagination::{Items, LimitParams, List, Page, PageParams};
use analisa_kredit::shared::pdf::Doc;

fn dec(s: &str) -> Decimal {
    s.parse().expect("decimal literal")
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid calendar date")
}

fn assert_validation<T: std::fmt::Debug>(result: Result<T, ApiError>, message: &str) {
    let err = result.expect_err("expected a validation error");
    assert_eq!(err.code, Code::Validation, "message was {:?}", err.message);
    assert_eq!(err.message, message);
}

// ---------------------------------------------------------------------------
// money.rs
// ---------------------------------------------------------------------------

#[test]
fn parse_rupiah_strips_currency_and_digit_separators() {
    assert_eq!(parse_rupiah("Rp 550,000,000").unwrap(), dec("550000000"));
    assert_eq!(parse_rupiah("Rp 550.000.000").unwrap(), dec("550000000"));
    assert_eq!(parse_rupiah("1,500,000").unwrap(), dec("1500000"));
    assert_eq!(parse_rupiah("250000").unwrap(), dec("250000"));
}

#[test]
fn parse_rupiah_keeps_the_negative_sign() {
    assert_eq!(parse_rupiah("-250,000").unwrap(), dec("-250000"));
    assert_eq!(parse_rupiah("-1.000.000").unwrap(), dec("-1000000"));
}

#[test]
fn parse_rupiah_rejects_empty_and_separator_only_input() {
    assert_validation(parse_rupiah(""), "Nominal tidak valid.");
    assert_validation(parse_rupiah("Rp"), "Nominal tidak valid.");
    assert_validation(parse_rupiah("-"), "Nominal tidak valid.");
}

#[test]
fn parse_rupiah_rejects_malformed_signs() {
    assert_validation(parse_rupiah("1-2"), "Nominal di luar batas.");
}

#[test]
fn parse_rupiah_accepts_the_max_money_boundary() {
    let max = dec(&MAX_MONEY.to_string());
    assert_eq!(parse_rupiah("9.999.999.999.999.999").unwrap(), max);
    // MAX_MONEY is exclusive at abs() > MAX_MONEY.
    assert_validation(
        parse_rupiah("10.000.000.000.000.000"),
        "Nominal di luar batas.",
    );
}

#[test]
fn parse_rupiah_rejects_values_that_overflow_i64() {
    assert_validation(
        parse_rupiah("99.999.999.999.999.999.999"),
        "Nominal di luar batas.",
    );
}

#[test]
fn parse_rupiah_rejects_i64_min_without_panicking() {
    // |i64::MIN| does not fit in i64, so the old abs() panicked in debug builds.
    assert_validation(
        parse_rupiah("-9223372036854775808"),
        "Nominal di luar batas.",
    );
}

#[test]
fn parse_rupiah_rejects_i64_max_as_out_of_range() {
    assert_validation(
        parse_rupiah("9223372036854775807"),
        "Nominal di luar batas.",
    );
}

#[test]
fn parse_percent_parses_and_rounds_to_four_places() {
    assert_eq!(parse_percent("0.75").unwrap(), dec("0.75"));
    assert_eq!(parse_percent("9").unwrap(), dec("9"));
    assert_eq!(parse_percent("1.234567").unwrap(), dec("1.2346"));
    assert_eq!(parse_percent("0").unwrap(), Decimal::ZERO);
}

#[test]
fn parse_percent_rejects_negative_and_non_numeric_input() {
    assert_validation(parse_percent("-0.5"), "Persen tidak boleh negatif.");
    assert_validation(parse_percent("abc"), "Persen tidak valid.");
}

#[test]
fn round_rp_rounds_to_the_nearest_hundred_rupiah() {
    assert_eq!(round_rp(dec("22916666.66")), dec("22916700"));
    assert_eq!(round_rp(dec("4125000")), dec("4125000"));
    assert_eq!(round_rp(dec("149")), dec("100"));
    assert_eq!(round_rp(dec("151")), dec("200"));
}

#[test]
fn round_rp_rounds_midpoints_half_up() {
    // 250 / 100 = 2.5: nearest-even previously produced 200; half-up gives 300.
    assert_eq!(round_rp(dec("250")), dec("300"));
    // Symmetric for negatives: away from zero, not toward it.
    assert_eq!(round_rp(dec("-250")), dec("-300"));
}

#[test]
fn round_rp_leaves_values_off_the_midpoint_unchanged() {
    assert_eq!(round_rp(dec("249")), dec("200"));
    assert_eq!(round_rp(dec("251")), dec("300"));
    assert_eq!(round_rp(dec("-249")), dec("-200"));
    assert_eq!(round_rp(dec("-251")), dec("-300"));
}

#[test]
fn compute_provision_matches_evidence() {
    // 550,000,000 x 0.75% = 4,125,000.
    assert_eq!(
        compute_provision(dec("550000000"), dec("0.75")),
        dec("4125000")
    );
}

#[test]
fn compute_provision_rounds_to_two_decimals() {
    // 999 x 0.333% = 3.32667 -> 3.33.
    assert_eq!(compute_provision(dec("999"), dec("0.333")), dec("3.33"));
}

#[test]
fn flat_installment_matches_evidence() {
    // 550,000,000 / 24 = 22,916,666.67 -> 22,916,700; 9% flat = 4,125,000/month.
    let a = compute_installment(dec("550000000"), 24, dec("9"), "flat");
    assert_eq!(a.angsuran_bunga, dec("4125000"));
    assert_eq!(a.angsuran_pokok, dec("22916700"));
    assert_eq!(a.jumlah_angsuran, dec("27041700"));
}

#[test]
fn flat_term_zero_is_clamped_to_one_installment() {
    let a = compute_installment(dec("550000000"), 0, dec("9"), "flat");
    assert_eq!(a.angsuran_bunga, dec("4125000"));
    assert_eq!(a.angsuran_pokok, dec("550000000"));
    assert_eq!(a.jumlah_angsuran, dec("554125000"));
}

#[test]
fn unknown_system_falls_back_to_flat() {
    let flat = compute_installment(dec("550000000"), 24, dec("9"), "flat");
    let other = compute_installment(dec("550000000"), 24, dec("9"), "menurun");
    assert_eq!(other.angsuran_bunga, flat.angsuran_bunga);
    assert_eq!(other.angsuran_pokok, flat.angsuran_pokok);
    assert_eq!(other.jumlah_angsuran, flat.jumlah_angsuran);
}

#[test]
fn annuity_installment_matches_reference_value() {
    // 24 annuity payments at 9%/year on 550,000,000: 25,126,608.25.
    let a = compute_installment(dec("550000000"), 24, dec("9"), "anuitas");
    assert_eq!(a.angsuran_bunga, dec("4125000"));
    assert_eq!(a.angsuran_pokok, dec("21001608.25"));
    assert_eq!(a.jumlah_angsuran, dec("25126608.25"));
}

#[test]
fn zero_rate_annuity_divides_the_principal_evenly() {
    let a = compute_installment(dec("550000000"), 24, dec("0"), "anuitas");
    assert_eq!(a.angsuran_bunga, Decimal::ZERO);
    assert_eq!(a.angsuran_pokok, dec("22916666.67"));
    assert_eq!(a.jumlah_angsuran, dec("22916666.67"));
}

#[test]
fn due_date_matches_evidence() {
    let r = date(2026, 9, 16);
    assert_eq!(due_date(r, 24), date(2028, 9, 16));
}

#[test]
fn due_date_zero_term_is_the_disbursement_date() {
    let r = date(2026, 9, 16);
    assert_eq!(due_date(r, 0), r);
}

#[test]
fn add_months_clamps_to_the_end_of_a_short_month() {
    assert_eq!(add_months(date(2026, 1, 31), 1), Some(date(2026, 2, 28)));
    assert_eq!(add_months(date(2026, 3, 31), 1), Some(date(2026, 4, 30)));
}

#[test]
fn add_months_handles_leap_february() {
    assert_eq!(add_months(date(2024, 1, 31), 1), Some(date(2024, 2, 29)));
    assert_eq!(add_months(date(2024, 2, 29), 12), Some(date(2025, 2, 28)));
    assert_eq!(add_months(date(2024, 2, 29), 48), Some(date(2028, 2, 29)));
}

#[test]
fn add_months_crosses_the_year_boundary() {
    assert_eq!(add_months(date(2026, 12, 15), 1), Some(date(2027, 1, 15)));
    assert_eq!(add_months(date(2026, 1, 15), 12), Some(date(2027, 1, 15)));
}

#[test]
fn due_date_clamps_a_month_end_disbursement() {
    assert_eq!(due_date(date(2026, 1, 31), 1), date(2026, 2, 28));
}

// ---------------------------------------------------------------------------
// pdf.rs
// ---------------------------------------------------------------------------

#[test]
fn produces_valid_header_and_trailer() {
    let mut d = Doc::new("Laporan Uji");
    d.kv("Nama", "Contoh (uji) \\ aman");
    d.blank();
    d.line("Baris panjang ".repeat(30));
    let bytes = d.into_pdf();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Type /Catalog"));
    assert!(text.contains("Laporan Uji"));
}

#[test]
fn escapes_parens_and_backslash() {
    assert_eq!(Doc::escape("a(b)\\c"), "a\\(b\\)\\\\c");
}

#[test]
fn pdf_embeds_line_and_key_value_text() {
    let mut d = Doc::new("Judul Uji");
    d.line("Baris isi laporan");
    d.kv("Nominal", "Rp 1.000");
    let bytes = d.into_pdf();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Baris isi laporan"));
    assert!(text.contains("Nominal: Rp 1.000"));
}

#[test]
fn pdf_escapes_parentheses_in_the_content_stream() {
    let mut d = Doc::new("Judul");
    d.line("Obyek (uji)");
    let text = String::from_utf8_lossy(&d.into_pdf()).into_owned();
    assert!(text.contains("Obyek \\(uji\\)"), "stream: {text}");
}

#[test]
fn empty_document_still_renders_one_page() {
    let bytes = Doc::new("Kosong").into_pdf();
    let text = String::from_utf8_lossy(&bytes);
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(text.contains("/Count 1"));
}

#[test]
fn long_document_paginates_after_fifty_body_lines() {
    let mut d = Doc::new("Panjang");
    for i in 0..51 {
        d.line(format!("Baris {i}"));
    }
    let text = String::from_utf8_lossy(&d.into_pdf()).into_owned();
    assert!(text.contains("/Count 2"), "stream: {text}");
}

#[test]
fn escape_maps_winansi_substitutes_and_drops_control_bytes() {
    assert_eq!(Doc::escape("≤ ≥ ±"), "<= >= +/-");
    assert_eq!(Doc::escape("–—’“”×"), "--'\"\"x");
    assert_eq!(Doc::escape("\t\u{1}"), "  ");
    assert_eq!(Doc::escape("中"), "?");
}

// ---------------------------------------------------------------------------
// pagination.rs
// ---------------------------------------------------------------------------

#[test]
fn page_params_default_to_the_first_page_of_twenty_five() {
    let p = PageParams::default().resolve().unwrap();
    assert_eq!(p.page, 1);
    assert_eq!(p.per_page, 25);
    assert_eq!(p.offset, 0);
}

#[test]
fn page_params_compute_the_offset_and_accept_the_bounds() {
    let p = PageParams {
        page: Some(3),
        per_page: Some(10),
    }
    .resolve()
    .unwrap();
    assert_eq!(p.offset, 20);

    assert_eq!(
        PageParams {
            page: Some(1),
            per_page: Some(1)
        }
        .resolve()
        .unwrap()
        .per_page,
        1
    );
    assert_eq!(
        PageParams {
            page: Some(1),
            per_page: Some(200)
        }
        .resolve()
        .unwrap()
        .per_page,
        200
    );
}

#[test]
fn page_params_reject_a_page_below_one() {
    let err = PageParams {
        page: Some(0),
        per_page: None,
    }
    .resolve()
    .map(|_| ())
    .expect_err("page 0 is rejected");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "page minimal 1.");
    assert_eq!(err.fields.unwrap()["page"], serde_json::json!("minimal 1"));

    assert_validation(
        PageParams {
            page: Some(-5),
            per_page: None,
        }
        .resolve()
        .map(|_| ()),
        "page minimal 1.",
    );
}

#[test]
fn page_params_reject_per_page_outside_one_to_two_hundred() {
    for per_page in [0, -1, 201] {
        assert_validation(
            PageParams {
                page: Some(1),
                per_page: Some(per_page),
            }
            .resolve()
            .map(|_| ()),
            "per_page harus 1..200.",
        );
    }
}

#[test]
fn limit_params_default_and_boundaries() {
    assert_eq!(
        LimitParams { limit: None }.resolve(10).unwrap(),
        10,
        "missing limit uses the caller default"
    );
    assert_eq!(LimitParams { limit: Some(1) }.resolve(10).unwrap(), 1);
    assert_eq!(LimitParams { limit: Some(50) }.resolve(10).unwrap(), 50);
    for limit in [0, -1, 51] {
        assert_validation(
            LimitParams { limit: Some(limit) }.resolve(10),
            "limit harus 1..50.",
        );
    }
}

#[test]
fn list_carries_page_metadata_and_serializes() {
    let page = Page {
        page: 2,
        per_page: 10,
        offset: 10,
    };
    let list = List::new(vec![1, 2], 42, &page);
    assert_eq!(list.items, vec![1, 2]);
    assert_eq!(list.total, 42);
    assert_eq!(list.page, 2);
    assert_eq!(list.per_page, 10);

    let json = serde_json::to_value(&list).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "items": [1, 2],
            "total": 42,
            "page": 2,
            "per_page": 10
        })
    );
}

#[test]
fn items_serializes_as_a_plain_wrapper() {
    let items = Items::new(vec!["a", "b"]);
    assert_eq!(items.items, vec!["a", "b"]);
    assert_eq!(
        serde_json::to_value(&items).unwrap(),
        serde_json::json!({ "items": ["a", "b"] })
    );
}

#[test]
fn query_params_deserialize_missing_fields_as_none() {
    let page: PageParams = serde_json::from_str("{}").expect("empty query");
    assert_eq!(page.page, None);
    assert_eq!(page.per_page, None);

    let page: PageParams = serde_json::from_str(r#"{"page":2}"#).expect("page only");
    assert_eq!(page.page, Some(2));
    assert_eq!(page.per_page, None);

    let limit: LimitParams = serde_json::from_str("{}").expect("empty limit query");
    assert_eq!(limit.limit, None);
}

// ---------------------------------------------------------------------------
// audit.rs
// ---------------------------------------------------------------------------

fn headers_with(name: &'static str, value: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(name, value.parse::<HeaderValue>().expect("header value"));
    headers
}

#[test]
fn client_ip_returns_the_first_forwarded_address() {
    let headers = headers_with("x-forwarded-for", "203.0.113.7, 10.0.0.1");
    assert_eq!(client_ip(&headers), Some("203.0.113.7".to_string()));
}

#[test]
fn client_ip_trims_surrounding_whitespace() {
    let headers = headers_with("x-forwarded-for", "  203.0.113.7 , 10.0.0.1");
    assert_eq!(client_ip(&headers), Some("203.0.113.7".to_string()));
}

#[test]
fn client_ip_is_none_for_unparseable_values() {
    assert_eq!(client_ip(&headers_with("x-forwarded-for", "unknown")), None);
    assert_eq!(
        client_ip(&headers_with("x-forwarded-for", "203.0.113.7:443")),
        None
    );
}

#[test]
fn client_ip_is_none_without_the_header() {
    assert_eq!(client_ip(&HeaderMap::new()), None);
}

#[test]
fn client_ip_is_none_for_blank_values() {
    assert_eq!(client_ip(&headers_with("x-forwarded-for", "")), None);
    assert_eq!(client_ip(&headers_with("x-forwarded-for", "   ")), None);
    assert_eq!(
        client_ip(&headers_with("x-forwarded-for", "  , 10.0.0.1")),
        None
    );
}

#[test]
fn client_ip_is_none_for_non_ascii_header_bytes() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_bytes(b"\xff").expect("obs-text header value"),
    );
    assert_eq!(client_ip(&headers), None);
}

#[test]
fn client_ip_header_lookup_is_case_insensitive() {
    let headers = headers_with("X-Forwarded-For", "198.51.100.9");
    assert_eq!(client_ip(&headers), Some("198.51.100.9".to_string()));
}

#[test]
fn client_ip_keeps_ipv6_addresses_intact() {
    let headers = headers_with("x-forwarded-for", "::1, 10.0.0.1");
    assert_eq!(client_ip(&headers), Some("::1".to_string()));
}
