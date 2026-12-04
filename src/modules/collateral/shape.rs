//! Agunan form maps: jenis kelompok -> bentuk and child table.

use super::*;

pub(super) const LTV_MAX: Decimal = Decimal::from_parts(75, 0, 0, false, 0);

pub(super) fn shape_of(group: &str, code: &str) -> &'static str {
    match group {
        "TABUNGAN" | "DEPOSITO" => "TABUNGAN_DEPOSITO",
        "KENDARAAN" => "KENDARAAN",
        "TANAH_BANGUNAN" => "TANAH_BANGUNAN",
        "KIOS" => "KIOS",
        "SPH" => "SK",
        "SK" if code == "812" => "IJAZAH",
        _ => "SK",
    }
}

pub(super) fn child_table(shape: &str) -> &'static str {
    match shape {
        "TANAH_BANGUNAN" => "agunan_tanah",
        "KENDARAAN" => "agunan_kendaraan",
        "KIOS" => "agunan_kios",
        "TABUNGAN_DEPOSITO" => "agunan_cash_collateral",
        _ => "agunan_sk",
    }
}
