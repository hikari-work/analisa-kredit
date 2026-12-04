//! Sandi rules R1-R3 and R6.

use super::*;

pub(super) fn validate(v: &CreditCodeInput) -> Vec<(&'static str, String)> {
    let mut e: Vec<(&'static str, String)> = Vec::new();

    let required = [
        ("kategori_debitur", v.kategori_debitur.as_str()),
        ("jenis_kredit", v.jenis_kredit.as_str()),
        ("sifat_kredit", v.sifat_kredit.as_str()),
        ("jenis_penggunaan", v.jenis_penggunaan.as_str()),
        ("orientasi_penggunaan", v.orientasi_penggunaan.as_str()),
        ("sektor_ekonomi", v.sektor_ekonomi.as_str()),
        ("lokasi_proyek", v.lokasi_proyek.as_str()),
        ("jenis_suku_bunga", v.jenis_suku_bunga.as_str()),
        ("jenis_laporan_agunan", v.jenis_laporan_agunan.as_str()),
        ("skim_akad_kredit", v.skim_akad_kredit.as_str()),
        ("kredit_program", v.kredit_program.as_str()),
        ("golongan_penjamin", v.golongan_penjamin.as_str()),
        ("bmpk", v.bmpk.as_str()),
        ("golongan_nasabah", v.golongan_nasabah.as_str()),
    ];
    for (field, val) in required {
        if val.is_empty() {
            e.push((field, "wajib diisi".to_string()));
        }
    }

    match v.nilai_proyek {
        None => e.push(("nilai_proyek", "wajib diisi".to_string())),
        Some(n) => {
            if n < Decimal::ZERO {
                e.push(("nilai_proyek", "tidak boleh negatif".to_string()));
            } else if matches!(v.jenis_penggunaan.as_str(), "10" | "20") && n == Decimal::ZERO {
                e.push((
                    "nilai_proyek",
                    "harus lebih besar dari 0 untuk jenis penggunaan 10/20".to_string(),
                ));
            }
        }
    }

    if matches!(v.jenis_penggunaan.as_str(), "35" | "39") {
        if v.nilai_proyek.map(|n| n != Decimal::ZERO).unwrap_or(false) {
            e.push((
                "nilai_proyek",
                "harus 0 untuk jenis penggunaan 35/39".to_string(),
            ));
        }
        if v.kategori_debitur != "99" {
            e.push((
                "kategori_debitur",
                "harus 99 untuk jenis penggunaan 35/39".to_string(),
            ));
        }
        if v.orientasi_penggunaan != "9" {
            e.push((
                "orientasi_penggunaan",
                "harus 9 untuk jenis penggunaan 35/39".to_string(),
            ));
        }
    }

    let others = [
        ("frekuensi_restruk", v.frekuensi_restruk.is_some()),
        ("awal_restruk", v.awal_restruk.is_some()),
        ("akhir_restruk", v.akhir_restruk.is_some()),
    ];
    if v.cara_restruk.is_none() {
        if others.iter().any(|(_, exists)| *exists) {
            e.push((
                "cara_restruk",
                "wajib diisi bila mengisi data restrukturisasi".to_string(),
            ));
        }
    } else {
        for (field, exists) in others {
            if !exists {
                e.push((field, "wajib diisi bila cara_restruk diisi".to_string()));
            }
        }
    }
    if let (Some(a), Some(b)) = (v.awal_restruk, v.akhir_restruk)
        && a > b
    {
        e.push((
            "akhir_restruk",
            "tidak boleh sebelum awal_restruk".to_string(),
        ));
    }
    if let Some(f) = v.frekuensi_restruk
        && f < 0
    {
        e.push(("frekuensi_restruk", "tidak boleh negatif".to_string()));
    }
    e
}

pub(super) async fn check_refs(
    st: &AppState,
    v: &CreditCodeInput,
) -> ApiResult<Vec<(&'static str, String)>> {
    let checks = [
        (
            "kategori_debitur",
            "ref_kategori_debitur",
            v.kategori_debitur.as_str(),
        ),
        ("jenis_kredit", "ref_jenis_kredit", v.jenis_kredit.as_str()),
        ("sifat_kredit", "ref_sifat_kredit", v.sifat_kredit.as_str()),
        (
            "jenis_penggunaan",
            "ref_jenis_penggunaan",
            v.jenis_penggunaan.as_str(),
        ),
        (
            "orientasi_penggunaan",
            "ref_orientasi_penggunaan",
            v.orientasi_penggunaan.as_str(),
        ),
        (
            "sektor_ekonomi",
            "ref_sektor_ekonomi",
            v.sektor_ekonomi.as_str(),
        ),
        ("lokasi_proyek", "ref_kabupaten", v.lokasi_proyek.as_str()),
        (
            "jenis_suku_bunga",
            "ref_jenis_suku_bunga",
            v.jenis_suku_bunga.as_str(),
        ),
        (
            "jenis_laporan_agunan",
            "ref_jenis_laporan_agunan",
            v.jenis_laporan_agunan.as_str(),
        ),
        (
            "skim_akad_kredit",
            "ref_skim_akad",
            v.skim_akad_kredit.as_str(),
        ),
        (
            "kredit_program",
            "ref_kredit_program",
            v.kredit_program.as_str(),
        ),
        (
            "golongan_penjamin",
            "ref_golongan_penjamin",
            v.golongan_penjamin.as_str(),
        ),
        ("bmpk", "ref_bmpk", v.bmpk.as_str()),
        (
            "golongan_nasabah",
            "ref_golongan_nasabah",
            v.golongan_nasabah.as_str(),
        ),
    ];
    let mut errs = Vec::new();
    for (field, table, code) in checks {
        if code.is_empty() {
            continue;
        }
        let ok = sqlx::query_scalar::<_, bool>(&format!(
            "SELECT EXISTS(SELECT 1 FROM {table} WHERE kode=$1)"
        ))
        .bind(code)
        .fetch_one(&st.pool)
        .await?;
        if !ok {
            errs.push((field, "kode tidak ditemukan".to_string()));
        }
    }
    if let Some(code) = &v.cara_restruk {
        let ok = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM ref_cara_restruk WHERE kode=$1)",
        )
        .bind(code)
        .fetch_one(&st.pool)
        .await?;
        if !ok {
            errs.push(("cara_restruk", "kode tidak ditemukan".to_string()));
        }
    }
    Ok(errs)
}
