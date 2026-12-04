//! Wire enum normalization.

use super::*;

pub(super) const MAX_CSV_BYTES: usize = 10 * 1024 * 1024;

pub(super) const CSV_HEADER: [&str; 16] = [
    "status_milik",
    "nama_pemilik",
    "kode_ljk",
    "nomor_pinjaman",
    "sistem_angsuran",
    "jangka_waktu",
    "kualitas",
    "jenis_penggunaan",
    "plafon",
    "bakidebet",
    "tunggakan_bunga",
    "tunggakan_pokok",
    "total_angsuran",
    "status_permohonan",
    "digabung",
    "keterangan",
];

pub(super) const OWNERSHIP_STATUS: &[(&str, &str)] = &[
    ("1", "DEBITUR"),
    ("2", "PENDAMPING"),
    ("3", "PENJAMIN"),
    ("4", "PEMILIK_PENGURUS"),
];

pub(super) const INSTALLMENT_SYSTEM: &[(&str, &str)] = &[
    ("ANUITAS", "ANUITAS"),
    ("BT", "BT"),
    ("EFEKTIF", "EFEKTIF"),
    ("FLAT", "FLAT"),
    ("RC", "RC"),
];

pub(super) const QUALITY: &[(&str, &str)] = &[
    ("1", "LANCAR"),
    ("2", "DPK"),
    ("3", "KURANG_LANCAR"),
    ("4", "DIRAGUKAN"),
    ("5", "MACET"),
];

pub(super) const USAGE_KIND: &[(&str, &str)] = &[
    ("10", "MODAL_KERJA"),
    ("20", "INVESTASI"),
    ("35", "KONSUMSI_KENDARAAN"),
    ("39", "KONSUMSI_LAINNYA"),
];

pub(super) const APPLICATION_STATUS: &[(&str, &str)] = &[
    ("1", "TETAP_JALAN"),
    ("2", "DIGABUNG"),
    ("3", "DILUNASI"),
    ("4", "TAKE_OVER"),
];

pub(super) fn norm_enum(
    input: &str,
    table: &[(&'static str, &'static str)],
) -> Option<&'static str> {
    let s = input.trim();
    table
        .iter()
        .find(|(k, l)| *k == s || l.eq_ignore_ascii_case(s))
        .map(|(_, l)| *l)
}

pub(super) fn bool_str(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "y" | "ya" | "iya" | "true" | "t" | "1" => Some(true),
        "n" | "tidak" | "false" | "f" | "0" | "" => Some(false),
        _ => None,
    }
}

pub(super) fn bad(field: &str, msg: impl Into<String>) -> ApiError {
    let msg = msg.into();
    ApiError::validation(format!("{field}: {msg}")).field(field, msg)
}

pub(super) fn is_npl(k: &str) -> bool {
    matches!(k, "KURANG_LANCAR" | "DIRAGUKAN" | "MACET")
}
