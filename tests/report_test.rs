//! Unit coverage for the report (laporan) module, run through the public API.
//!
//! Catalog completeness is asserted against the shipped seed migration, so the
//! suite needs neither Postgres nor S3.

// The frozen harness assigns `has_body` without reading it on one branch.
#[allow(unused_assignments)]
mod common;

use std::collections::HashMap;

use analisa_kredit::error::Code;
use analisa_kredit::modules::report::{
    Catalog, CatalogItem, CatalogKind, CreditInfo, DebtorInfo, PageBreak, RenderBody, build_doc,
    full_address, kind_meta, normalize_kind, opt_rp, pdf_response, required_credit, required_nik,
    resolve_page_breaks, sanitize_filename, selected_from_query, value_code, value_kind,
};
use analisa_kredit::shared::pdf::Doc;
use axum::http::{StatusCode, header};
use rust_decimal::Decimal;
use serde_json::{Value, json};

fn pb(field: &str) -> PageBreak {
    PageBreak {
        field: field.into(),
        label: field.into(),
        kind: "page_break".into(),
    }
}

fn debtor_full() -> DebtorInfo {
    DebtorInfo {
        cif: "0000000000000001".into(),
        nik: "3303160707740000".into(),
        nama: "Budi Santoso".into(),
        alamat: Some("Jl. Merdeka 1".into()),
        rt: "005".into(),
        rw: "013".into(),
        desa: Some("Pengadegan".into()),
        kecamatan: Some("Pengadegan".into()),
        kabupaten: Some("Purbalingga".into()),
        provinsi: Some("Jawa Tengah".into()),
    }
}

fn debtor_short() -> DebtorInfo {
    DebtorInfo {
        cif: "0000000000000001".into(),
        nik: "3303160707740000".into(),
        nama: "Budi Santoso".into(),
        alamat: Some("Jl. A".into()),
        rt: "1".into(),
        rw: "2".into(),
        desa: Some("D".into()),
        kecamatan: Some("K".into()),
        kabupaten: Some("B".into()),
        provinsi: None,
    }
}

fn credit() -> CreditInfo {
    CreditInfo {
        status: "Persetujuan Komite".into(),
        plafon: Decimal::new(975_000_000, 0),
        jangka_waktu: 18,
        jumlah_angsuran: Decimal::new(12_500_000, 0),
    }
}

#[test]
fn kind_meta_maps_known_legacy_ids_and_rejects_unknown() {
    assert_eq!(kind_meta(1), Some(("ANALISA", "Analisa")));
    assert_eq!(kind_meta(2), Some(("LEGALITAS", "Legalitas")));
    assert_eq!(kind_meta(9), Some(("UJICOBA", "Ujicoba")));
    assert_eq!(kind_meta(0), None);
    assert_eq!(kind_meta(3), None);
    assert_eq!(kind_meta(52), None);
}

#[test]
fn kind_normalization_accepts_enum_and_legacy_id() {
    assert_eq!(normalize_kind("ANALISA"), Some(1));
    assert_eq!(normalize_kind(" legalitas "), Some(2));
    assert_eq!(normalize_kind("UJICOBA"), Some(9));
    assert_eq!(normalize_kind("1"), Some(1));
    assert_eq!(normalize_kind("9"), Some(9));
    assert_eq!(normalize_kind("3"), None);
    assert_eq!(normalize_kind(""), None);
    assert_eq!(normalize_kind("ANALISA_5C"), None);
    assert_eq!(normalize_kind("   "), None);
}

#[test]
fn value_kind_accepts_names_numbers_and_rejects_other_shapes() {
    assert_eq!(value_kind(&json!("ANALISA")), Some(1));
    assert_eq!(value_kind(&json!(" 2 ")), Some(2));
    assert_eq!(value_kind(&json!(9)), Some(9));
    assert_eq!(value_kind(&json!(3)), None);
    assert_eq!(value_kind(&json!(1.5)), None);
    assert_eq!(value_kind(&json!(true)), None);
    assert_eq!(value_kind(&Value::Null), None);
    assert_eq!(value_kind(&json!({"jenis": 1})), None);
}

#[test]
fn value_code_trims_strings_and_rejects_empty() {
    assert_eq!(value_code(&json!(" 10 ")), Some("10".to_string()));
    assert_eq!(value_code(&json!("   ")), None);
    assert_eq!(value_code(&json!(52)), Some("52".to_string()));
    assert_eq!(value_code(&json!(true)), None);
    assert_eq!(value_code(&Value::Null), None);
}

#[test]
fn page_break_selection_dedups_and_preserves_order() {
    let allowed = vec![pb("pb1"), pb("pb2"), pb("pb10")];
    let got = resolve_page_breaks(&["pb2".into(), "pb1".into(), "pb2".into()], &allowed).unwrap();
    assert_eq!(got, vec!["pb2", "pb1"]);
}

#[test]
fn page_break_input_is_trimmed_before_matching() {
    let got = resolve_page_breaks(
        &[" pb1 ".to_string(), "pb2".to_string()],
        &[pb("pb1"), pb("pb2")],
    )
    .expect("trimmed fields match the catalog");
    assert_eq!(got, vec!["pb1", "pb2"]);
}

#[test]
fn unknown_page_break_is_unprocessable_with_field_error() {
    let err = resolve_page_breaks(&["pb5".into()], &[pb("pb1")]).unwrap_err();
    assert_eq!(err.code, Code::Unprocessable);
    assert_eq!(err.message, "page_break pb5 tidak ada pada laporan ini.");
    assert_eq!(
        err.fields
            .as_ref()
            .and_then(|f| f.get("page_breaks"))
            .and_then(Value::as_str),
        Some("pb5 tidak dikenal")
    );
}

#[test]
fn exactly_29_page_breaks_is_accepted() {
    let allowed: Vec<PageBreak> = (1..=29).map(|n| pb(&format!("pb{n}"))).collect();
    let input: Vec<String> = allowed.iter().map(|p| p.field.clone()).collect();
    let got = resolve_page_breaks(&input, &allowed).expect("29 unique page breaks");
    assert_eq!(got.len(), 29);
}

#[test]
fn more_than_29_page_breaks_is_unprocessable() {
    let allowed: Vec<PageBreak> = (1..=30).map(|n| pb(&format!("pb{n}"))).collect();
    let input: Vec<String> = allowed.iter().map(|p| p.field.clone()).collect();
    let err = resolve_page_breaks(&input, &allowed).unwrap_err();
    assert_eq!(err.code, Code::Unprocessable);
    assert_eq!(
        err.fields
            .as_ref()
            .and_then(|f| f.get("page_breaks"))
            .and_then(Value::as_str),
        Some("maksimal 29")
    );
}

#[test]
fn duplicate_page_breaks_do_not_count_toward_the_limit() {
    let allowed: Vec<PageBreak> = (1..=29).map(|n| pb(&format!("pb{n}"))).collect();
    let input: Vec<String> = allowed
        .iter()
        .flat_map(|p| [p.field.clone(), p.field.clone()])
        .collect();
    let got = resolve_page_breaks(&input, &allowed).expect("dedup happens before the limit");
    assert_eq!(got.len(), 29);
}

#[test]
fn query_picks_only_pb_y_and_sorts_numerically() {
    let mut q = HashMap::new();
    q.insert("pb10".to_string(), "y".to_string());
    q.insert("pb2".to_string(), "N".to_string());
    q.insert("pb1".to_string(), "y".to_string());
    q.insert("jenis".to_string(), "y".to_string());
    q.insert("pb0".to_string(), "y".to_string());
    q.insert("pb100".to_string(), "y".to_string());
    assert_eq!(selected_from_query(&q), vec!["pb1", "pb10"]);
}

#[test]
fn query_accepts_uppercase_y_and_bounds_pb_to_99() {
    let mut q = HashMap::new();
    q.insert("pb99".to_string(), "Y".to_string());
    q.insert("pb9".to_string(), "y".to_string());
    q.insert("PB8".to_string(), "y".to_string());
    q.insert("pbY".to_string(), "y".to_string());
    assert_eq!(selected_from_query(&q), vec!["pb9", "pb99"]);
}

#[test]
fn sanitize_filename_keeps_safe_characters_and_falls_back() {
    assert_eq!(
        sanitize_filename("laporan-10-analisa_keuangan-10752024100275724.pdf"),
        "laporan-10-analisa_keuangan-10752024100275724.pdf"
    );
    assert_eq!(sanitize_filename("a b/c?.pdf"), "abc.pdf");
    assert_eq!(sanitize_filename("é.pdf"), ".pdf");
    assert_eq!(sanitize_filename("***"), "laporan.pdf");
    assert_eq!(sanitize_filename(""), "laporan.pdf");
}

#[test]
fn required_nik_rejects_missing_and_malformed_values() {
    let err = required_nik(None, "id_debitur", 16).unwrap_err();
    assert_eq!(err.code, Code::NotFound);
    assert_eq!(err.message, "Debitur tidak ditemukan.");

    let err = required_nik(Some("   ".into()), "id_debitur", 16).unwrap_err();
    assert_eq!(err.code, Code::NotFound);

    for bad in [
        "123",
        "330316070774000",
        "33031607077400000",
        "330316070774000A",
    ] {
        let err = required_nik(Some(bad.into()), "id_debitur", 16).unwrap_err();
        assert_eq!(err.code, Code::Validation, "input {bad}");
        assert_eq!(
            err.fields
                .as_ref()
                .and_then(|f| f.get("id_debitur"))
                .and_then(Value::as_str),
            Some("harus 16 digit"),
            "input {bad}"
        );
    }
}

#[test]
fn required_nik_trims_and_accepts_16_digits() {
    assert_eq!(
        required_nik(Some(" 3303160707740000 ".into()), "id_debitur", 16).unwrap(),
        "3303160707740000"
    );
    assert_eq!(
        required_nik(Some("0000000000000000".into()), "id_debitur", 16).unwrap(),
        "0000000000000000"
    );
}

#[test]
fn required_credit_requires_a_non_empty_value() {
    let err = required_credit(None).unwrap_err();
    assert_eq!(err.code, Code::NotFound);
    assert_eq!(err.message, "Kredit tidak ditemukan.");

    let err = required_credit(Some("  ".into())).unwrap_err();
    assert_eq!(err.code, Code::NotFound);

    assert_eq!(
        required_credit(Some(" 10752024100275724 ".into())).unwrap(),
        "10752024100275724"
    );
}

#[test]
fn page_break_serde_round_trips_snake_case_fields() {
    let page_break = PageBreak {
        field: "pb1".into(),
        label: "Pendapatan Usaha".into(),
        kind: "page_break".into(),
    };
    let value = serde_json::to_value(&page_break).unwrap();
    assert_eq!(
        value,
        json!({"field": "pb1", "label": "Pendapatan Usaha", "kind": "page_break"})
    );
    let back: PageBreak = serde_json::from_value(value).unwrap();
    assert_eq!(back.field, "pb1");
    assert_eq!(back.label, "Pendapatan Usaha");
    assert_eq!(back.kind, "page_break");
}

#[test]
fn catalog_dto_serializes_spec_shape() {
    let catalog = Catalog {
        jenis: vec![CatalogKind {
            jenis: "ANALISA",
            legacy_id: 1,
            nama: "Analisa",
            laporan: vec![
                CatalogItem {
                    kode: 10,
                    nama: "Analisa Keuangan".into(),
                    template_key: Some("analisa_keuangan".into()),
                    page_breaks: vec![PageBreak {
                        field: "pb1".into(),
                        label: "Pendapatan Usaha".into(),
                        kind: "page_break".into(),
                    }],
                },
                CatalogItem {
                    kode: 38,
                    nama: "Checklist SPK thn 2025".into(),
                    template_key: None,
                    page_breaks: Vec::new(),
                },
            ],
        }],
    };
    let value = serde_json::to_value(&catalog).unwrap();
    let group = &value["jenis"][0];
    assert_eq!(group["jenis"], json!("ANALISA"));
    assert_eq!(group["legacy_id"], json!(1));
    assert_eq!(group["nama"], json!("Analisa"));
    assert_eq!(group["laporan"][0]["kode"], json!(10));
    assert_eq!(
        group["laporan"][0]["template_key"],
        json!("analisa_keuangan")
    );
    assert_eq!(group["laporan"][0]["page_breaks"][0]["field"], json!("pb1"));
    assert!(group["laporan"][1]["template_key"].is_null());
    assert_eq!(group["laporan"][1]["page_breaks"], json!([]));
}

#[test]
fn render_body_deserializes_with_default_page_breaks() {
    let body: RenderBody = serde_json::from_value(json!({
        "jenis": "ANALISA",
        "nama_laporan": 10,
        "id_debitur": "3303160707740000",
        "id_kredit": "10752024100275724",
    }))
    .unwrap();
    assert_eq!(body.id_debitur.as_deref(), Some("3303160707740000"));
    assert_eq!(body.id_kredit.as_deref(), Some("10752024100275724"));
    assert!(body.page_breaks.is_empty());

    let body: RenderBody = serde_json::from_value(json!({
        "jenis": 1,
        "nama_laporan": "10",
        "id_debitur": "3303160707740000",
        "id_kredit": "10752024100275724",
        "page_breaks": ["pb1", "pb2"],
    }))
    .unwrap();
    assert_eq!(body.jenis, Some(json!(1)));
    assert_eq!(body.nama_laporan, Some(json!("10")));
    assert_eq!(body.page_breaks, vec!["pb1", "pb2"]);
}

#[test]
fn full_address_joins_present_parts_in_order() {
    assert_eq!(
        full_address(&debtor_full()),
        "Jl. Merdeka 1, RT 005 RW 013, Desa Pengadegan, Kec. Pengadegan, Kab. Purbalingga, Prov. Jawa Tengah"
    );
}

#[test]
fn full_address_omits_missing_and_blank_parts() {
    let debtor = DebtorInfo {
        alamat: Some("   ".into()),
        desa: Some(String::new()),
        kecamatan: None,
        kabupaten: Some(String::new()),
        provinsi: Some("Jawa Tengah".into()),
        ..debtor_full()
    };
    assert_eq!(full_address(&debtor), "RT 005 RW 013, Prov. Jawa Tengah");
}

#[test]
fn opt_rp_formats_amounts_and_dash() {
    assert_eq!(opt_rp(Some(Decimal::new(975_000_000, 0))), "Rp 975000000");
    assert_eq!(opt_rp(Some(Decimal::new(1250, 2))), "Rp 12.50");
    assert_eq!(opt_rp(None), "-");
}

#[tokio::test]
async fn pdf_response_sets_pdf_headers_and_body() {
    let resp =
        pdf_response(vec![b'%', b'P', b'D', b'F'], "laporan-1-a.pdf").expect("valid header value");
    assert_eq!(resp.status(), StatusCode::OK);
    let header_value = |name| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    assert_eq!(
        header_value(header::CONTENT_TYPE).as_deref(),
        Some("application/pdf")
    );
    assert_eq!(
        header_value(header::CONTENT_DISPOSITION).as_deref(),
        Some("attachment; filename=\"laporan-1-a.pdf\"")
    );
    assert_eq!(
        header_value(header::CACHE_CONTROL).as_deref(),
        Some("no-store")
    );
    assert_eq!(
        header_value(header::X_CONTENT_TYPE_OPTIONS).as_deref(),
        Some("nosniff")
    );
    let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body collected");
    assert_eq!(&body[..], b"%PDF");
}

#[test]
fn pdf_response_rejects_header_injection_in_filename() {
    let err = pdf_response(Vec::new(), "laporan\n.pdf").unwrap_err();
    assert_eq!(err.code, Code::Internal);
    assert_eq!(err.message, "Nama berkas tidak valid.");
}

#[tokio::test]
async fn build_doc_renders_debtor_credit_and_page_break_labels() {
    let state = common::lazy_state();
    let labels = vec!["Agunan".to_string(), "Pinjaman".to_string()];
    let pdf = build_doc(
        &state.pool,
        "1",
        "Permohonan Kredit",
        "10752024100275724",
        &debtor_short(),
        &credit(),
        &labels,
    )
    .await
    .into_pdf();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(!pdf.is_empty());

    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("1 - Permohonan Kredit"));
    assert!(text.contains("Debitur: Budi Santoso"));
    assert!(text.contains("NIK: 3303160707740000"));
    assert!(
        !text.contains("NIK: 0000000000000001"),
        "NIK label must print the NIK, not the CIF"
    );
    assert!(text.contains("Alamat: Jl. A, RT 1 RW 2, Desa D, Kec. K, Kab. B"));
    assert!(text.contains("Kredit: 10752024100275724"));
    assert!(text.contains("Plafon: Rp 975000000"));
    assert!(text.contains("Jangka Waktu: 18 bulan"));
    assert!(text.contains("Angsuran: Rp 12500000"));
    assert!(text.contains("Status: Persetujuan Komite"));
    assert!(text.contains("PAGE BREAKS"));
    assert!(text.contains("- Agunan"));
    assert!(text.contains("- Pinjaman"));
    assert!(!text.contains("Prov."));
}

#[tokio::test]
async fn build_doc_without_page_breaks_renders_dash() {
    let state = common::lazy_state();
    let pdf = build_doc(
        &state.pool,
        "1",
        "Permohonan Kredit",
        "10752024100275724",
        &debtor_short(),
        &credit(),
        &[],
    )
    .await
    .into_pdf();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("PAGE BREAKS"));
    assert!(text.contains("(-)"));
}

#[test]
fn doc_pdf_starts_with_header_and_ends_with_trailer() {
    let mut doc = Doc::new("Laporan Uji");
    doc.kv("Nama", "Contoh");
    doc.blank();
    doc.line("Baris isi");
    let pdf = doc.into_pdf();
    assert!(!pdf.is_empty());
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Type /Catalog"));
}

#[test]
fn doc_title_and_key_values_affect_output() {
    let mut first = Doc::new("Laporan Analisa");
    first.kv("Debitur", "Budi Santoso");
    let mut second = Doc::new("Laporan Legalitas");
    second.kv("Debitur", "Budi Santoso");
    let first_pdf = first.into_pdf();
    let second_pdf = second.into_pdf();
    assert_ne!(first_pdf, second_pdf);
    let text = String::from_utf8_lossy(&first_pdf);
    assert!(text.contains("Laporan Analisa"));
    assert!(text.contains("Debitur: Budi Santoso"));
}

#[test]
fn doc_long_content_spans_multiple_pages() {
    let mut doc = Doc::new("Laporan Panjang");
    for n in 0..200 {
        doc.line(format!("baris {n}"));
    }
    let pdf = doc.into_pdf();
    let text = String::from_utf8_lossy(&pdf);
    let pages = text.matches("/Type /Page ").count();
    assert!(pages >= 2, "expected multiple pages, got {pages}");
}

#[tokio::test]
async fn report_routes_reject_missing_token_before_validation() {
    let app = common::lazy_app();
    let reply = common::post_json(&app, "/api/v1/laporan/render", json!({"page_breaks": 5})).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));

    let reply = common::get(&app, "/api/v1/laporan/10/pdf").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

const SEED_SQL: &str = include_str!("../migrations/0003_ref_lain.sql");

struct SeedReport {
    kode: i16,
    jenis: i16,
    nama: String,
    template_key: Option<String>,
    page_breaks: String,
}

fn seed_reports() -> Vec<SeedReport> {
    let insert_at = SEED_SQL
        .find("INSERT INTO ref_laporan")
        .expect("seed insert for ref_laporan");
    let insert = &SEED_SQL[insert_at..];
    let values_at = insert.find("VALUES").expect("VALUES keyword");
    let rows = &insert[values_at + "VALUES".len()..];
    let end = rows
        .find("ON CONFLICT DO NOTHING;")
        .expect("end of ref_laporan seed");
    split_sql_tuples(&rows[..end])
        .into_iter()
        .map(|fields| {
            assert_eq!(fields.len(), 6, "unexpected seed tuple: {fields:?}");
            SeedReport {
                kode: fields[0].parse().expect("kode"),
                jenis: fields[1].parse().expect("jenis"),
                nama: fields[2].clone(),
                template_key: if fields[3] == "NULL" {
                    None
                } else {
                    Some(fields[3].clone())
                },
                page_breaks: fields[4].trim_end_matches("::jsonb").to_string(),
            }
        })
        .collect()
}

fn split_sql_tuples(sql: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = sql.chars().collect();
    let mut tuples = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '(' {
            i += 1;
            continue;
        }
        i += 1;
        let mut depth = 0usize;
        let mut in_str = false;
        let mut cur = String::new();
        let mut fields: Vec<String> = Vec::new();
        while i < chars.len() {
            let c = chars[i];
            if in_str {
                if c == '\'' {
                    if i + 1 < chars.len() && chars[i + 1] == '\'' {
                        cur.push('\'');
                        i += 2;
                        continue;
                    }
                    in_str = false;
                } else {
                    cur.push(c);
                }
            } else if c == '\'' {
                in_str = true;
            } else if c == '(' {
                depth += 1;
                cur.push(c);
            } else if c == ')' {
                if depth == 0 {
                    fields.push(cur.trim().to_string());
                    tuples.push(fields);
                    i += 1;
                    break;
                }
                depth -= 1;
                cur.push(c);
            } else if c == ',' && depth == 0 {
                fields.push(cur.trim().to_string());
                cur.clear();
            } else {
                cur.push(c);
            }
            i += 1;
        }
    }
    tuples
}

#[test]
fn seed_catalog_defines_all_35_unique_reports() {
    let reports = seed_reports();
    assert_eq!(reports.len(), 35, "seed must define 35 reports");
    assert!(reports.iter().all(|r| !r.nama.trim().is_empty()));

    let mut codes: Vec<i16> = reports.iter().map(|r| r.kode).collect();
    codes.sort_unstable();
    let mut unique = codes.clone();
    unique.dedup();
    assert_eq!(unique.len(), 35, "report codes must be unique");

    let expected_codes = vec![
        1, 2, 4, 6, 8, 9, 10, 12, 17, 18, 20, 21, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 34, 36,
        38, 39, 40, 43, 45, 46, 47, 48, 50, 51, 52,
    ];
    assert_eq!(unique, expected_codes, "catalog codes must match SPEC 3.2");
}

#[test]
fn seed_catalog_categories_map_to_legacy_kinds() {
    let reports = seed_reports();
    let count = |jenis: i16| reports.iter().filter(|r| r.jenis == jenis).count();
    assert_eq!((count(1), count(2), count(9)), (15, 19, 1));

    for r in &reports {
        let (kind, _) = kind_meta(r.jenis)
            .unwrap_or_else(|| panic!("kode {} has unknown jenis {}", r.kode, r.jenis));
        let expected = match r.jenis {
            1 => "ANALISA",
            2 => "LEGALITAS",
            9 => "UJICOBA",
            _ => unreachable!("jenis is constrained by the seed"),
        };
        assert_eq!(kind, expected, "kode {}", r.kode);
    }
}

#[test]
fn seed_catalog_template_keys_are_unique_and_known() {
    let reports = seed_reports();
    let mut slugs: Vec<String> = reports
        .iter()
        .filter_map(|r| r.template_key.clone())
        .collect();
    let total = slugs.len();
    slugs.sort();
    slugs.dedup();
    assert_eq!(slugs.len(), total, "template_key must be unique per report");

    let expected = vec![
        "analisa_keuangan",
        "check_list_new",
        "data_agunan",
        "data_debitur",
        "lembar_pertimbangan_komite_kredit_new",
        "padk_personal",
        "permohonan_kredit",
        "resume_data_agunan",
        "resume_slik",
        "sp3k",
        "spk_2026_januari",
        "standing_instruction",
        "surat_keterangan_sehat",
        "surat_permohonan_pengikatan",
    ];
    assert_eq!(
        slugs, expected,
        "template coverage must match the shipped seed"
    );
}

#[test]
fn seed_catalog_page_breaks_are_well_formed() {
    for r in seed_reports() {
        let parsed: Value = serde_json::from_str(&r.page_breaks)
            .unwrap_or_else(|e| panic!("kode {} page_breaks: {e}", r.kode));
        let items = parsed
            .as_array()
            .unwrap_or_else(|| panic!("kode {} page_breaks is not an array", r.kode));
        for item in items {
            assert!(
                item["field"]
                    .as_str()
                    .is_some_and(|field| field.starts_with("pb")),
                "kode {}: {item}",
                r.kode
            );
            assert!(item["label"].is_string(), "kode {}: {item}", r.kode);
            assert!(
                matches!(item["kind"].as_str(), Some("page_break" | "setting")),
                "kode {}: {item}",
                r.kode
            );
        }
    }
}
