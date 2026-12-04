//! Permohonan body validation, apply, and recompute.

use super::*;

pub(super) fn validate(p: &CreditApplication, positive_credit_limit: bool) -> ApiResult<()> {
    if !matches!(p.status_pinjaman, 1 | 2 | 3 | 5) {
        return Err(bad("status_pinjaman", "harus 1, 2, 3, atau 5"));
    }
    if p.kredit_ke < 1 {
        return Err(bad("kredit_ke", "minimal 1"));
    }
    if p.fasilitas_ke < 1 {
        return Err(bad("fasilitas_ke", "minimal 1"));
    }
    if !matches!(
        p.sistem_angsuran.as_str(),
        "anuitas" | "bt" | "efektif" | "flat" | "rc"
    ) {
        return Err(bad("sistem_angsuran", "tidak dikenal"));
    }
    if !money_ok(p.nominal_ajuan) || p.nominal_ajuan <= Decimal::ZERO {
        return Err(bad(
            "nominal_ajuan",
            "harus lebih dari 0 dan di bawah batas",
        ));
    }
    if !(1..=9).contains(&p.tipe_kredit) {
        return Err(bad("tipe_kredit", "harus 1..9"));
    }
    if !matches!(p.jenis_penggunaan, 10 | 20 | 35 | 39) {
        return Err(bad("jenis_penggunaan", "harus 10, 20, 35, atau 39"));
    }
    if p.tujuan_penggunaan.trim().is_empty() {
        return Err(bad("tujuan_penggunaan", "wajib diisi"));
    }
    if !money_ok(p.plafon) || p.plafon > p.nominal_ajuan {
        return Err(bad("plafon", "tidak boleh melebihi nominal_ajuan"));
    }
    if positive_credit_limit && p.plafon <= Decimal::ZERO {
        return Err(bad("plafon", "harus lebih dari 0"));
    }
    if !(1..=600).contains(&p.jangka_waktu) {
        return Err(bad("jangka_waktu", "harus 1..600"));
    }
    if p.suku_bunga < Decimal::ZERO || p.suku_bunga > PERCENT_MAX {
        return Err(bad("suku_bunga", "harus 0..99.9999"));
    }
    if p.provisi < Decimal::ZERO || p.provisi > PERCENT_MAX {
        return Err(bad("provisi", "harus 0..99.9999"));
    }
    if !money_ok(p.biaya_administrasi) {
        return Err(bad("biaya_administrasi", "tidak boleh negatif"));
    }
    if p.harga_pertanggungan.map(|h| !money_ok(h)).unwrap_or(false) {
        return Err(bad("harga_pertanggungan", "tidak boleh negatif"));
    }
    if p.asuransi_jiwa < 0 {
        return Err(bad("asuransi_jiwa", "tidak boleh negatif"));
    }

    if matches!(p.tipe_kredit, 4 | 5) && p.harga_pertanggungan.is_none() {
        return Err(bad("harga_pertanggungan", "wajib untuk tipe kredit ini"));
    }
    if matches!(p.tipe_kredit, 1 | 2 | 3 | 6) && p.harga_pertanggungan.is_some() {
        return Err(bad(
            "harga_pertanggungan",
            "harus kosong untuk tipe kredit ini",
        ));
    }
    if p.tipe_kredit == 7 && matches!(p.status_pinjaman, 1 | 5) && p.harga_pertanggungan.is_some() {
        return Err(bad(
            "harga_pertanggungan",
            "harus kosong untuk tipe kredit ini",
        ));
    }

    if !(1..=4).contains(&p.angsuran_via) {
        return Err(bad("angsuran_via", "harus 1..4"));
    }
    if p.angsuran_via == 2 && p.nomor_rekening.is_none() {
        return Err(bad("nomor_rekening", "wajib bila angsuran_via=2"));
    }
    if p.angsuran_via == 3 && (p.nomor_unit.is_none() || p.tanggal_pensiun.is_none()) {
        return Err(bad(
            "nomor_unit",
            "nomor_unit dan tanggal_pensiun wajib bila angsuran_via=3",
        ));
    }

    match p.sistem_angsuran.as_str() {
        "bt" | "rc" => {
            if p.sumber_dana_pelunasan
                .as_deref()
                .map(str::trim)
                .map(str::is_empty)
                .unwrap_or(true)
            {
                return Err(bad(
                    "sumber_dana_pelunasan",
                    "wajib untuk sistem angsuran ini",
                ));
            }
        }
        _ => {
            if p.sumber_dana_pelunasan
                .as_deref()
                .map(str::trim)
                .map(|s| !s.is_empty())
                .unwrap_or(false)
            {
                return Err(bad(
                    "sumber_dana_pelunasan",
                    "harus kosong untuk sistem angsuran ini",
                ));
            }
        }
    }

    if let Some(ltv) = p.agunan_ltv {
        if !(1..=4).contains(&ltv) {
            return Err(bad("agunan_ltv", "harus 1..4"));
        }
        if p.tipe_kredit == 2 && matches!(ltv, 3 | 4) {
            return Err(bad(
                "agunan_ltv",
                "tidak boleh 3 atau 4 untuk tipe kredit ini",
            ));
        }
        if p.tipe_kredit == 3 && matches!(ltv, 1 | 2 | 4) {
            return Err(bad(
                "agunan_ltv",
                "tidak boleh 1, 2, atau 4 untuk tipe kredit ini",
            ));
        }
        if p.tipe_kredit == 7 && matches!(ltv, 1..=3) {
            return Err(bad(
                "agunan_ltv",
                "tidak boleh 1, 2, atau 3 untuk tipe kredit ini",
            ));
        }
    }

    if p.ao.trim().is_empty() {
        return Err(bad("ao", "wajib diisi"));
    }
    if !matches!(p.kewenangan, 10 | 20 | 40 | 50) {
        return Err(bad("kewenangan", "harus 10, 20, 40, atau 50"));
    }
    Ok(())
}

pub(super) fn apply_body(
    m: &Map<String, Value>,
    p: &mut CreditApplication,
    partial: bool,
) -> ApiResult<()> {
    if let Some(v) = take(m, partial, "id_debitur")? {
        let s = req_text(v, "id_debitur")?;
        if !(s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit())) {
            return Err(bad("id_debitur", "harus 16 digit"));
        }
        p.cif = s;
    }
    if let Some(v) = take(m, partial, "status_pinjaman")? {
        p.status_pinjaman = small(v, "status_pinjaman")?;
    }
    if let Some(v) = take(m, partial, "kredit_ke")? {
        p.kredit_ke = small(v, "kredit_ke")?;
    }
    if let Some(v) = take(m, partial, "fasilitas_ke")? {
        p.fasilitas_ke = small(v, "fasilitas_ke")?;
    }
    if let Some(v) = take(m, partial, "sistem_angsuran")? {
        p.sistem_angsuran = req_text(v, "sistem_angsuran")?;
    }
    if let Some(v) = take(m, partial, "nominal_ajuan")? {
        p.nominal_ajuan = money(v, "nominal_ajuan")?;
    }
    if let Some(v) = take(m, partial, "tipe_kredit")? {
        p.tipe_kredit = small(v, "tipe_kredit")?;
    }
    if let Some(v) = m.get("harga_pertanggungan") {
        p.harga_pertanggungan = opt_money(v, "harga_pertanggungan")?;
    }
    if let Some(v) = take(m, partial, "jenis_penggunaan")? {
        p.jenis_penggunaan = small(v, "jenis_penggunaan")?;
    }
    if let Some(v) = take(m, partial, "tujuan_penggunaan")? {
        p.tujuan_penggunaan = req_text(v, "tujuan_penggunaan")?;
    }
    if let Some(v) = take(m, partial, "plafon")? {
        p.plafon = money(v, "plafon")?;
    }
    if let Some(v) = take(m, partial, "jangka_waktu")? {
        p.jangka_waktu = small(v, "jangka_waktu")?;
    }
    if let Some(v) = take(m, partial, "suku_bunga")? {
        p.suku_bunga = money(v, "suku_bunga")?;
    }
    if let Some(v) = take(m, partial, "provisi")? {
        p.provisi = money(v, "provisi")?;
    }
    if let Some(v) = m.get("realisasi") {
        p.realisasi = opt_date(v, "realisasi")?;
    }
    if let Some(v) = m.get("biaya_administrasi") {
        p.biaya_administrasi = opt_money(v, "biaya_administrasi")?.unwrap_or_default();
    }
    if let Some(v) = take(m, partial, "ao")? {
        p.ao = req_text(v, "ao")?;
    }
    if let Some(v) = take(m, partial, "angsuran_via")? {
        p.angsuran_via = small(v, "angsuran_via")?;
    }
    if let Some(v) = m.get("nomor_rekening") {
        p.nomor_rekening = opt_text(v, "nomor_rekening")?;
    }
    if let Some(v) = m.get("nomor_unit") {
        p.nomor_unit = opt_text(v, "nomor_unit")?;
    }
    if let Some(v) = m.get("tanggal_pensiun") {
        p.tanggal_pensiun = opt_date(v, "tanggal_pensiun")?;
    }
    if let Some(v) = m.get("kode_linkage") {
        p.kode_linkage = opt_text(v, "kode_linkage")?;
    }
    if let Some(v) = m.get("kode_obligor") {
        p.kode_obligor = opt_text(v, "kode_obligor")?;
    }
    if let Some(v) = m.get("agunan_ltv") {
        p.agunan_ltv = opt_small(v, "agunan_ltv")?;
    }
    if let Some(v) = m.get("sumber_dana_pelunasan") {
        p.sumber_dana_pelunasan = opt_text(v, "sumber_dana_pelunasan")?;
    }
    if let Some(v) = take(m, partial, "asuransi_jiwa")? {
        p.asuransi_jiwa = small(v, "asuransi_jiwa")?;
    }
    if let Some(v) = m.get("pengadilan_negeri") {
        p.pengadilan_negeri = opt_text(v, "pengadilan_negeri")?;
    }
    if let Some(v) = take(m, partial, "kewenangan")? {
        p.kewenangan = small(v, "kewenangan")?;
    }
    if let Some(v) = m.get("nomor_persetujuan_kredit") {
        p.nomor_persetujuan_kredit = opt_text(v, "nomor_persetujuan_kredit")?;
    }
    if let Some(v) = m.get("tanggal_persetujuan_kredit") {
        p.tanggal_persetujuan_kredit = opt_date(v, "tanggal_persetujuan_kredit")?;
    }
    Ok(())
}

pub(super) fn recompute(p: &mut CreditApplication) {
    p.nominal_provisi = compute_provision(p.plafon, p.provisi);
    let a = compute_installment(
        p.plafon,
        p.jangka_waktu as i32,
        p.suku_bunga,
        &p.sistem_angsuran,
    );
    p.angsuran_bunga = a.angsuran_bunga;
    p.angsuran_pokok = a.angsuran_pokok;
    p.jumlah_angsuran = a.jumlah_angsuran;
    p.jatuh_tempo = p.realisasi.map(|r| due_date(r, p.jangka_waktu as i32));
}
