//! Relasi and detail validation rules.

use super::*;

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct RelationInput {
    #[serde(default)]
    pub(super) nilai_diagunkan: Option<Decimal>,
    #[serde(default)]
    pub(super) pengikatan: Option<String>,
    #[serde(default)]
    pub(super) peringkat: Option<i16>,
    #[serde(default)]
    pub(super) nilai_pengikatan: Option<Decimal>,
    #[serde(default)]
    pub(super) notaris: Option<String>,
    #[serde(default)]
    pub(super) id_penjamin: Option<String>,
}

pub(super) fn non_empty(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

pub(super) fn validate_relation(r: &RelationInput) -> ApiResult<()> {
    let value = r
        .nilai_diagunkan
        .ok_or_else(|| field_err("nilai_diagunkan", "wajib diisi"))?;
    if value <= Decimal::ZERO {
        return Err(field_err("nilai_diagunkan", "harus lebih dari 0"));
    }
    let binding = non_empty(&r.pengikatan).ok_or_else(|| field_err("pengikatan", "wajib diisi"))?;

    if binding == "01" {
        if r.peringkat.is_none() {
            return Err(field_err("peringkat", "wajib untuk pengikatan 01"));
        }
    } else if r.peringkat.is_some() {
        return Err(field_err(
            "peringkat",
            "harus kosong bila pengikatan bukan 01",
        ));
    }

    if matches!(binding, "01" | "03" | "04" | "05") {
        if r.nilai_pengikatan.is_none() {
            return Err(field_err("nilai_pengikatan", "wajib diisi"));
        }
        if non_empty(&r.notaris).is_none() {
            return Err(field_err("notaris", "wajib diisi"));
        }
    }

    if non_empty(&r.id_penjamin).is_none() {
        return Err(field_err("id_penjamin", "wajib diisi"));
    }
    Ok(())
}

pub(super) const DATE_FIELDS: [&str; 8] = [
    "tanggal_sertifikat",
    "tanggal_ukur",
    "tanggal_penilaian_kjpp",
    "masa_berlaku_stnk",
    "tanggal",
    "jatuh_tempo",
    "tanggal_terbit",
    "tanggal_blokir",
];

pub(super) fn require_detail(d: &Map<String, Value>, key: &str) -> ApiResult<()> {
    match d.get(key).and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => Ok(()),
        _ => Err(field_err(key, "wajib diisi")),
    }
}

pub(super) fn validate_detail(shape: &str, d: &Map<String, Value>) -> ApiResult<()> {
    match shape {
        "TANAH_BANGUNAN" => {
            for k in ["nomor_sertifikat", "atas_nama"] {
                require_detail(d, k)?;
            }
            match detail_dec(d, "luas_tanah") {
                Some(v) if v > Decimal::ZERO => {}
                _ => return Err(field_err("luas_tanah", "wajib dan harus lebih dari 0")),
            }
        }
        "KENDARAAN" => {
            for k in ["nomor_polisi", "merk", "tipe", "atas_nama", "nomor_mesin"] {
                require_detail(d, k)?;
            }
            match detail_dec(d, "tahun_pembuatan") {
                Some(v) if (Decimal::from(1900)..=Decimal::from(2100)).contains(&v) => {}
                _ => return Err(field_err("tahun_pembuatan", "harus 1900..2100")),
            }
        }
        "KIOS" => {
            for k in ["nomor", "lokasi", "atas_nama"] {
                require_detail(d, k)?;
            }
        }
        "TABUNGAN_DEPOSITO" => {
            for k in ["jenis_rekening", "nomor_rekening", "atas_nama"] {
                require_detail(d, k)?;
            }
            match detail_dec(d, "nominal_blokir") {
                Some(v) if v > Decimal::ZERO => {}
                _ => return Err(field_err("nominal_blokir", "wajib dan harus lebih dari 0")),
            }
        }
        "IJAZAH" => {
            for k in [
                "nomor",
                "tanggal",
                "kelulusan",
                "atas_nama",
                "dikeluarkan_oleh",
                "disahkan_oleh",
            ] {
                require_detail(d, k)?;
            }
        }
        _ => {
            for k in ["nomor", "tanggal", "atas_nama"] {
                require_detail(d, k)?;
            }
        }
    }

    for key in DATE_FIELDS {
        if let Some(v) = d.get(key)
            && !v.is_null()
        {
            let s = v
                .as_str()
                .ok_or_else(|| field_err(key, "harus tanggal YYYY-MM-DD"))?;
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| field_err(key, "harus tanggal YYYY-MM-DD"))?;
        }
    }
    Ok(())
}

pub(super) fn parent_values(
    shape: &str,
    d: &Map<String, Value>,
) -> ApiResult<(Decimal, Decimal, Decimal, Decimal)> {
    if shape == "TANAH_BANGUNAN" {
        let has_building = d
            .get("ada_bangunan")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let market_land = detail_dec(d, "nilai_pasar_tanah").unwrap_or(Decimal::ZERO);
        let market_building = if has_building {
            detail_dec(d, "nilai_pasar_bangunan").unwrap_or(Decimal::ZERO)
        } else {
            Decimal::ZERO
        };
        let appr_p = detail_dec(d, "nilai_appraisal_pasar_tanah").unwrap_or(Decimal::ZERO)
            + if has_building {
                detail_dec(d, "nilai_appraisal_pasar_bangunan").unwrap_or(Decimal::ZERO)
            } else {
                Decimal::ZERO
            };
        let appr_l = detail_dec(d, "nilai_appraisal_likuidasi_tanah").unwrap_or(Decimal::ZERO)
            + if has_building {
                detail_dec(d, "nilai_appraisal_likuidasi_bangunan").unwrap_or(Decimal::ZERO)
            } else {
                Decimal::ZERO
            };
        let market = market_land + market_building;
        let bank = (market * Decimal::new(8, 1)).round_dp(2);
        Ok((market, bank, appr_p, appr_l))
    } else {
        let market =
            detail_dec(d, "nilai_pasar").ok_or_else(|| field_err("nilai_pasar", "wajib diisi"))?;
        let bank =
            detail_dec(d, "nilai_bank").ok_or_else(|| field_err("nilai_bank", "wajib diisi"))?;
        if market < Decimal::ZERO || bank < Decimal::ZERO {
            return Err(field_err("nilai_pasar", "tidak boleh negatif"));
        }
        let appr_p = detail_dec(d, "nilai_appraisal_pasar").unwrap_or(Decimal::ZERO);
        let appr_l = detail_dec(d, "nilai_appraisal_likuidasi").unwrap_or(Decimal::ZERO);
        Ok((market, bank, appr_p, appr_l))
    }
}
