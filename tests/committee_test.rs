//! Pure unit coverage for the loan-committee (komite) module.
//!
//! Every test here exercises a pure helper or a serde mapping: no Postgres,
//! S3, network, or filesystem I/O. Behavior comes from SPEC/12-loan-committee.md
//! and the module's public seam.

// The frozen harness assigns `has_body` without reading it; silence that one
// lint here rather than editing `tests/common/mod.rs`.
#[allow(unused_assignments)]
mod common;

use analisa_kredit::error::Code;
use analisa_kredit::modules::auth::AuthUser;
use analisa_kredit::modules::committee::{
    CollateralRow, DecisionBody, DispositionBody, Kind, ListQuery, MAX_BYTES, MAX_FILES,
    PatchDocumentBody, can_decide, can_delete_document, can_see, collateral_description,
    content_disposition, decision_label, division_label, f64v, parse_body, position_of,
    quality_code, role_can_write_division, role_for_authority, role_label, safe_file_name,
    sees_all, sha256_hex, sniff,
};
use analisa_kredit::shared::pagination::PageParams;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

const OFFICE: &str = "1075";

fn auth_user(role: &str, office: &str) -> AuthUser {
    AuthUser {
        id: Uuid::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888),
        username: format!("pengguna-{role}"),
        role: role.to_string(),
        kode_kantor: office.to_string(),
        kode_wilayah: None,
        must_change_password: false,
    }
}

fn collateral(kind: &str) -> CollateralRow {
    CollateralRow {
        jenis_nama: kind.to_string(),
        pengikatan: "APHT".to_string(),
        nilai_pasar: Decimal::ZERO,
        nilai_bank: Decimal::ZERO,
        nilai_appraisal_pasar: Decimal::ZERO,
        nilai_appraisal_likuidasi: Decimal::ZERO,
        nomor_sertifikat: None,
        luas_tanah: None,
        tanah_atas_nama: None,
        tanah_alamat: None,
        nilai_njop: None,
        nilai_model_a: None,
        nomor_polisi: None,
        merk: None,
        kendaraan_tipe: None,
        tahun_pembuatan: None,
        kios_nomor: None,
        kios_lokasi: None,
        sk_nomor: None,
        sk_atas_nama: None,
        nomor_rekening: None,
        cc_atas_nama: None,
        nominal_blokir: None,
    }
}

// --- Division write matrix -------------------------------------------------

#[test]
fn division_one_accepts_business_roles_only() {
    for role in [
        "AO",
        "KOMITE",
        "KEPALA_CABANG",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
    ] {
        assert!(
            role_can_write_division(role, 1),
            "role {role} harus boleh divisi 1"
        );
    }
    for role in ["ANALIS", "ADMIN", "AUDITOR", ""] {
        assert!(
            !role_can_write_division(role, 1),
            "role {role} tidak boleh divisi 1"
        );
    }
}

#[test]
fn division_two_is_analyst_only() {
    assert!(role_can_write_division("ANALIS", 2));
    for role in [
        "AO",
        "KOMITE",
        "KEPALA_CABANG",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
        "ADMIN",
        "AUDITOR",
    ] {
        assert!(
            !role_can_write_division(role, 2),
            "role {role} tidak boleh divisi 2"
        );
    }
}

#[test]
fn division_three_and_four_are_committee_only_except_admin_legal() {
    assert!(role_can_write_division("KOMITE", 3));
    assert!(!role_can_write_division("ANALIS", 3));
    assert!(!role_can_write_division("ADMIN", 3));
    assert!(!role_can_write_division("KEPALA_CABANG", 3));

    assert!(role_can_write_division("KOMITE", 4));
    assert!(role_can_write_division("ADMIN", 4));
    for role in ["AO", "ANALIS", "KEPALA_CABANG", "AUDITOR"] {
        assert!(
            !role_can_write_division(role, 4),
            "role {role} tidak boleh divisi 4"
        );
    }
}

#[test]
fn final_decision_division_is_never_writable_through_disposition() {
    for role in [
        "AO",
        "ANALIS",
        "KOMITE",
        "KEPALA_CABANG",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
        "ADMIN",
        "AUDITOR",
    ] {
        assert!(
            !role_can_write_division(role, 9),
            "role {role} tidak boleh divisi 9"
        );
    }
    assert!(!role_can_write_division("KOMITE", 0));
    assert!(!role_can_write_division("KOMITE", 5));
}

// --- Authority / decision matrix ------------------------------------------

#[test]
fn authority_maps_to_the_matching_deciding_role() {
    assert_eq!(role_for_authority(10), Some("KEPALA_CABANG"));
    assert_eq!(role_for_authority(20), Some("KEPALA_WILAYAH"));
    assert_eq!(role_for_authority(40), Some("DIREKTUR_BISNIS"));
    assert_eq!(role_for_authority(50), Some("DIREKTUR_UTAMA"));
    assert_eq!(role_for_authority(30), None);
    assert_eq!(role_for_authority(0), None);
}

#[test]
fn only_the_matching_role_or_admin_can_decide() {
    assert!(can_decide("KEPALA_CABANG", 10));
    assert!(!can_decide("KEPALA_CABANG", 20));
    assert!(can_decide("KEPALA_WILAYAH", 20));
    assert!(can_decide("DIREKTUR_BISNIS", 40));
    assert!(can_decide("DIREKTUR_UTAMA", 50));
    assert!(can_decide("ADMIN", 10));
    assert!(can_decide("ADMIN", 50));
    assert!(!can_decide("ANALIS", 10));
    assert!(!can_decide("AUDITOR", 50));
    assert!(!can_decide("KOMITE", 40));
    assert!(!can_decide("KEPALA_CABANG", 30));
}

// --- Labels and position ---------------------------------------------------

#[test]
fn labels_cover_every_division_and_decision_code() {
    assert_eq!(division_label(1), "BISNIS");
    assert_eq!(division_label(2), "ANALIS");
    assert_eq!(division_label(3), "RISIKO");
    assert_eq!(division_label(4), "LEGAL");
    assert_eq!(division_label(9), "PEMUTUS");
    assert_eq!(division_label(0), "LAINNYA");
    assert_eq!(division_label(5), "LAINNYA");

    assert_eq!(decision_label(1), "Merekomendasikan");
    assert_eq!(decision_label(2), "Tidak Merekomendasikan");
    assert_eq!(decision_label(3), "Menyetujui");
    assert_eq!(decision_label(4), "Tidak Menyetujui");
    assert_eq!(decision_label(0), "");
    assert_eq!(decision_label(9), "");
}

#[test]
fn role_labels_match_the_snapshot_vocabulary() {
    assert_eq!(role_label("AO"), "Account Officer");
    assert_eq!(role_label("ANALIS"), "Wakakas/Wakasi");
    assert_eq!(role_label("KOMITE"), "Komite");
    assert_eq!(role_label("KEPALA_CABANG"), "Kacab/Kabag");
    assert_eq!(role_label("KEPALA_WILAYAH"), "Kepala Wilayah / Divisi");
    assert_eq!(role_label("DIREKTUR_BISNIS"), "Direktur Bisnis");
    assert_eq!(role_label("DIREKTUR_UTAMA"), "Direktur Utama");
    assert_eq!(role_label("ADMIN"), "Administrator");
    assert_eq!(role_label("AUDITOR"), "Auditor");
    assert_eq!(role_label("TIDAK_DIKENAL"), "");
}

#[test]
fn position_of_is_the_role_label_or_none() {
    assert_eq!(position_of("AO"), Some("Account Officer"));
    assert_eq!(position_of("KEPALA_CABANG"), Some("Kacab/Kabag"));
    assert_eq!(position_of("TIDAK_DIKENAL"), None);
}

#[test]
fn collectibility_quality_codes_match_the_slik_scale() {
    assert_eq!(quality_code("LANCAR"), 1);
    assert_eq!(quality_code("DPK"), 2);
    assert_eq!(quality_code("KURANG_LANCAR"), 3);
    assert_eq!(quality_code("DIRAGUKAN"), 4);
    assert_eq!(quality_code("MACET"), 5);
    assert_eq!(quality_code("lancar"), 0);
    assert_eq!(quality_code(""), 0);
    assert_eq!(quality_code("UNKNOWN"), 0);
}

// --- Office scope ----------------------------------------------------------

#[test]
fn sees_all_roles_see_every_office() {
    for role in [
        "KOMITE",
        "ADMIN",
        "AUDITOR",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
    ] {
        assert!(
            sees_all(&auth_user(role, OFFICE)),
            "role {role} harus melihat semua kantor"
        );
    }
    assert!(!sees_all(&auth_user("AO", OFFICE)));
    assert!(!sees_all(&auth_user("ANALIS", OFFICE)));
    assert!(!sees_all(&auth_user("KEPALA_CABANG", OFFICE)));
}

#[test]
fn can_see_limits_office_bound_roles_to_their_own_branch() {
    let ao = auth_user("AO", OFFICE);
    assert!(can_see(&ao, OFFICE));
    assert!(!can_see(&ao, "9999"));

    let analis = auth_user("ANALIS", OFFICE);
    assert!(can_see(&analis, OFFICE));
    assert!(!can_see(&analis, "9999"));

    let komite = auth_user("KOMITE", OFFICE);
    assert!(can_see(&komite, "9999"));
    assert!(can_see(&komite, OFFICE));

    let wilayah = auth_user("KEPALA_WILAYAH", OFFICE);
    assert!(can_see(&wilayah, "9999"));
}

// --- Document delete rights ------------------------------------------------

#[test]
fn uploader_and_branch_leads_may_delete_a_document() {
    let author = auth_user("AO", OFFICE);
    assert!(can_delete_document(&author, author.id));

    let uploader = Uuid::from_u128(7);
    for role in [
        "ADMIN",
        "KEPALA_CABANG",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
    ] {
        assert!(
            can_delete_document(&auth_user(role, OFFICE), uploader),
            "role {role} harus boleh menghapus berkas"
        );
    }
}

#[test]
fn other_roles_cannot_delete_someone_elses_document() {
    let uploader = Uuid::from_u128(7);
    for role in ["ANALIS", "KOMITE", "AUDITOR"] {
        assert!(
            !can_delete_document(&auth_user(role, OFFICE), uploader),
            "role {role} tidak boleh menghapus berkas orang lain"
        );
    }
}

// --- File kind sniffing and metadata --------------------------------------

#[test]
fn sniff_detects_the_three_supported_magic_signatures() {
    assert_eq!(sniff(b"%PDF-1.7"), Some(Kind::Pdf));
    assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Kind::Jpeg));
    assert_eq!(
        sniff(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
        Some(Kind::Png)
    );
}

#[test]
fn sniff_rejects_unknown_short_and_empty_input() {
    assert_eq!(sniff(b"GIF89a"), None);
    assert_eq!(sniff(b"hello world"), None);
    assert_eq!(sniff(&[]), None);
    assert_eq!(sniff(&[0xFF, 0xD8]), None);
    assert_eq!(sniff(&[0x89, 0x50]), None);
    assert_eq!(sniff(&[0x25, 0x50, 0x44]), None);
}

#[test]
fn kind_maps_to_mime_type_and_extension() {
    assert_eq!(Kind::Pdf.mime(), "application/pdf");
    assert_eq!(Kind::Pdf.ext(), "pdf");
    assert_eq!(Kind::Jpeg.mime(), "image/jpeg");
    assert_eq!(Kind::Jpeg.ext(), "jpg");
    assert_eq!(Kind::Png.mime(), "image/png");
    assert_eq!(Kind::Png.ext(), "png");
}

#[test]
fn upload_limits_match_the_spec_boundaries() {
    assert_eq!(MAX_BYTES, 10_485_760);
    assert_eq!(MAX_FILES, 10);
}

// --- SHA-256 hashing and duplicate detection ------------------------------

#[test]
fn sha256_hex_matches_the_known_empty_vector() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(sha256_hex(b"").len(), 64);
}

#[test]
fn identical_content_hashes_equal_and_different_content_does_not() {
    let a = sha256_hex(b"%PDF-1.7 same bytes");
    let b = sha256_hex(b"%PDF-1.7 same bytes");
    let c = sha256_hex(b"%PDF-1.7 other bytes");
    assert_eq!(a, b, "isi identik harus terdeteksi sebagai duplikat");
    assert_ne!(a, c, "isi berbeda tidak boleh dianggap duplikat");
}

// --- Safe filenames --------------------------------------------------------

#[test]
fn missing_or_blank_filename_falls_back_to_berkas_with_extension() {
    assert_eq!(safe_file_name(None, "pdf").unwrap(), "berkas.pdf");
    assert_eq!(safe_file_name(Some(""), "jpg").unwrap(), "berkas.jpg");
    assert_eq!(safe_file_name(Some("   "), "png").unwrap(), "berkas.png");
}

#[test]
fn plain_filename_is_kept() {
    assert_eq!(
        safe_file_name(Some("  laporan-komite.pdf  "), "pdf").unwrap(),
        "laporan-komite.pdf"
    );
}

#[test]
fn path_separators_and_parent_traversal_are_rejected() {
    for name in ["../../etc/passwd", "sub/dir.pdf", "sub\\dir.pdf", ".."] {
        let err = safe_file_name(Some(name), "pdf").unwrap_err();
        assert_eq!(err.code, Code::Validation, "nama {name:?}");
        assert_eq!(err.message, "Nama file tidak valid.");
        let field = err
            .fields
            .as_ref()
            .and_then(|f| f.get("files"))
            .and_then(|v| v.as_str());
        assert_eq!(field, Some("nama file tidak valid"));
    }
}

#[test]
fn long_filename_is_truncated_to_255_characters() {
    let long = "x".repeat(300);
    let saved = safe_file_name(Some(&long), "pdf").unwrap();
    assert_eq!(saved.chars().count(), 255);
    assert_eq!(saved, "x".repeat(255));
}

#[test]
fn content_disposition_keeps_graphic_ascii_and_drops_quote_and_backslash() {
    assert_eq!(
        content_disposition("berkas.pdf").to_str().unwrap(),
        "inline; filename=\"berkas.pdf\""
    );
    assert_eq!(
        content_disposition("a\"b\\c.pdf").to_str().unwrap(),
        "inline; filename=\"abc.pdf\""
    );
}

#[test]
fn content_disposition_replaces_non_graphic_characters() {
    assert_eq!(
        content_disposition("fotó\n.jpg").to_str().unwrap(),
        "inline; filename=\"fot__.jpg\""
    );
}

// --- Uploaded-file DTO helpers --------------------------------------------

#[test]
fn f64v_converts_decimals_for_json() {
    assert_eq!(f64v(Decimal::new(4050, 2)), 40.5);
    assert_eq!(f64v(Decimal::ZERO), 0.0);
    assert_eq!(f64v(Decimal::new(4_264_205_850, 0)), 4_264_205_850.0);
    assert_eq!(f64v(Decimal::new(-15, 1)), -1.5);
}

// --- Request body mappings -------------------------------------------------

#[test]
fn disposition_body_parses_required_and_optional_fields() {
    let body: DispositionBody =
        parse_body(json!({"divisi": 2, "keputusan": 1, "catatan": "ok"})).unwrap();
    assert_eq!(body.divisi, 2);
    assert_eq!(body.keputusan, 1);
    assert_eq!(body.catatan, "ok");
    assert_eq!(body.syarat_covenant, None);

    let body: DispositionBody = parse_body(json!({
        "divisi": 1,
        "keputusan": 2,
        "catatan": "tidak",
        "syarat_covenant": null,
    }))
    .unwrap();
    assert_eq!(body.syarat_covenant, None);
}

#[test]
fn disposition_body_rejects_missing_and_unknown_fields() {
    let missing = parse_body::<DispositionBody>(json!({"divisi": 1, "keputusan": 1}))
        .err()
        .expect("missing catatan harus ditolak");
    assert_eq!(missing.code, Code::Validation);
    assert!(missing.message.starts_with("Body tidak valid"));

    let unknown = parse_body::<DispositionBody>(json!({
        "divisi": 1,
        "keputusan": 1,
        "catatan": "ok",
        "pemutus_id": "00000000-0000-0000-0000-000000000000",
    }))
    .err()
    .expect("field tak dikenal harus ditolak");
    assert_eq!(unknown.code, Code::Validation);
}

#[test]
fn decision_body_parses_with_and_without_covenant() {
    let body: DecisionBody = parse_body(json!({
        "keputusan": 3,
        "catatan": "setuju",
        "syarat_covenant": "wajib APHT",
    }))
    .unwrap();
    assert_eq!(body.keputusan, 3);
    assert_eq!(body.syarat_covenant.as_deref(), Some("wajib APHT"));

    let body: DecisionBody = parse_body(json!({"keputusan": 4, "catatan": "tolak"})).unwrap();
    assert_eq!(body.keputusan, 4);
    assert_eq!(body.syarat_covenant, None);
}

#[test]
fn decision_body_rejects_missing_and_unknown_fields() {
    let missing = parse_body::<DecisionBody>(json!({"keputusan": 3}))
        .err()
        .expect("catatan wajib");
    assert_eq!(missing.code, Code::Validation);

    let unknown = parse_body::<DecisionBody>(json!({
        "keputusan": 3,
        "catatan": "ok",
        "status": "DECIDED",
    }))
    .err()
    .expect("field tak dikenal harus ditolak");
    assert_eq!(unknown.code, Code::Validation);
}

#[test]
fn patch_document_body_requires_only_keterangan() {
    let body: PatchDocumentBody = parse_body(json!({"keterangan": "catatan"})).unwrap();
    assert_eq!(body.keterangan, "catatan");

    let missing = parse_body::<PatchDocumentBody>(json!({}))
        .err()
        .expect("keterangan wajib");
    assert_eq!(missing.code, Code::Validation);
    assert!(missing.message.starts_with("Body tidak valid"));

    let unknown = parse_body::<PatchDocumentBody>(json!({"keterangan": "x", "nama_asli": "y"}))
        .err()
        .expect("field tak dikenal harus ditolak");
    assert_eq!(unknown.code, Code::Validation);
}

// --- List query and pagination --------------------------------------------

#[test]
fn list_query_binds_every_filter_and_paging_field() {
    let q: ListQuery = serde_json::from_value(json!({
        "page": 2,
        "per_page": 50,
        "kriteria": 10,
        "kantor": "1075",
        "q": "surilah",
    }))
    .unwrap();
    assert_eq!(q.page, Some(2));
    assert_eq!(q.per_page, Some(50));
    assert_eq!(q.kriteria, Some(10));
    assert_eq!(q.kantor.as_deref(), Some("1075"));
    assert_eq!(q.q.as_deref(), Some("surilah"));

    let empty: ListQuery = serde_json::from_value(json!({})).unwrap();
    assert_eq!(empty.page, None);
    assert_eq!(empty.per_page, None);
    assert_eq!(empty.kriteria, None);
    assert_eq!(empty.kantor, None);
    assert_eq!(empty.q, None);
}

#[test]
fn list_query_rejects_a_non_numeric_kriteria() {
    assert!(serde_json::from_value::<ListQuery>(json!({"kriteria": "sepuluh"})).is_err());
}

#[test]
fn pagination_defaults_to_page_one_and_25_per_page() {
    let page = PageParams {
        page: None,
        per_page: None,
    }
    .resolve()
    .unwrap();
    assert_eq!(page.page, 1);
    assert_eq!(page.per_page, 25);
    assert_eq!(page.offset, 0);
}

#[test]
fn pagination_offset_follows_page_and_per_page() {
    let page = PageParams {
        page: Some(3),
        per_page: Some(50),
    }
    .resolve()
    .unwrap();
    assert_eq!(page.offset, 100);

    let page = PageParams {
        page: Some(2),
        per_page: Some(1),
    }
    .resolve()
    .unwrap();
    assert_eq!(page.offset, 1);
}

#[test]
fn pagination_rejects_page_below_one() {
    for page in [Some(0), Some(-1)] {
        let err = PageParams {
            page,
            per_page: None,
        }
        .resolve()
        .err()
        .expect("page tidak valid");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.message, "page minimal 1.");
        let field = err
            .fields
            .as_ref()
            .and_then(|f| f.get("page"))
            .and_then(|v| v.as_str());
        assert_eq!(field, Some("minimal 1"));
    }
}

#[test]
fn pagination_rejects_per_page_outside_one_to_200() {
    for per_page in [Some(0), Some(201), Some(-5)] {
        let err = PageParams {
            page: None,
            per_page,
        }
        .resolve()
        .err()
        .expect("per_page tidak valid");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.message, "per_page harus 1..200.");
    }

    for per_page in [1, 200] {
        let page = PageParams {
            page: None,
            per_page: Some(per_page),
        }
        .resolve()
        .unwrap();
        assert_eq!(page.per_page, per_page);
    }
}

// --- Collateral description (detail mapping) ------------------------------

#[test]
fn collateral_description_renders_a_certificate_with_location() {
    let mut row = collateral("Tanah Tegalan");
    row.nomor_sertifikat = Some("01255".to_string());
    row.luas_tanah = Some(Decimal::new(2127, 0));
    row.tanah_atas_nama = Some("Khasanah Ansori".to_string());
    row.tanah_alamat = Some("Panunggalan".to_string());
    assert_eq!(
        collateral_description(&row),
        "Tanah Tegalan No. 01255 Luas 2127 M2 Atas Nama Khasanah Ansori Lokasi di Panunggalan"
    );
}

#[test]
fn collateral_description_omits_an_empty_certificate_location() {
    let mut row = collateral("Tanah Pekarangan");
    row.nomor_sertifikat = Some("99".to_string());
    row.luas_tanah = Some(Decimal::new(100, 0));
    row.tanah_atas_nama = Some("Budi".to_string());
    row.tanah_alamat = Some(String::new());
    assert_eq!(
        collateral_description(&row),
        "Tanah Pekarangan No. 99 Luas 100 M2 Atas Nama Budi"
    );
}

#[test]
fn collateral_description_renders_a_vehicle() {
    let mut row = collateral("Kendaraan");
    row.nomor_polisi = Some("AB 1234 CD".to_string());
    row.merk = Some("Toyota".to_string());
    row.kendaraan_tipe = Some("Avanza".to_string());
    row.tahun_pembuatan = Some(2019);
    assert_eq!(
        collateral_description(&row),
        "Kendaraan Toyota Avanza AB 1234 CD (2019)"
    );
}

#[test]
fn collateral_description_renders_a_kios() {
    let mut row = collateral("Kios");
    row.kios_nomor = Some("12".to_string());
    row.kios_lokasi = Some("Pasar Baru".to_string());
    assert_eq!(
        collateral_description(&row),
        "Kios Nomor 12 Lokasi Pasar Baru"
    );
}

#[test]
fn collateral_description_renders_an_sk() {
    let mut row = collateral("SK");
    row.sk_nomor = Some("99".to_string());
    row.sk_atas_nama = Some("Budi".to_string());
    assert_eq!(collateral_description(&row), "SK Nomor 99 Atas Nama Budi");
}

#[test]
fn collateral_description_renders_cash_collateral() {
    let mut row = collateral("Deposito");
    row.nomor_rekening = Some("123456".to_string());
    row.cc_atas_nama = Some("Budi".to_string());
    row.nominal_blokir = Some(Decimal::new(5_000_000, 0));
    assert_eq!(
        collateral_description(&row),
        "Deposito Rekening 123456 Atas Nama Budi Nominal 5000000"
    );
}

#[test]
fn collateral_description_falls_back_to_the_asset_type() {
    let row = collateral("Mesin");
    assert_eq!(collateral_description(&row), "Mesin");
}
