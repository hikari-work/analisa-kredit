//! Sandi request parsing.

use super::*;

pub(super) const WRITE_ROLES: [&str; 1] = ["ANALIS"];

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct RefRow {
    pub(super) kode: String,
    pub(super) nama: String,
}

#[derive(Serialize)]
pub(super) struct CreditCodeInput {
    pub(super) kategori_debitur: String,
    pub(super) jenis_kredit: String,
    pub(super) sifat_kredit: String,
    pub(super) jenis_penggunaan: String,
    pub(super) orientasi_penggunaan: String,
    pub(super) sektor_ekonomi: String,
    pub(super) lokasi_proyek: String,
    pub(super) nilai_proyek: Option<Decimal>,
    pub(super) jenis_suku_bunga: String,
    pub(super) jenis_laporan_agunan: String,
    pub(super) skim_akad_kredit: String,
    pub(super) kredit_program: String,
    pub(super) golongan_penjamin: String,
    pub(super) bmpk: String,
    pub(super) golongan_nasabah: String,
    pub(super) cara_restruk: Option<String>,
    pub(super) frekuensi_restruk: Option<i16>,
    pub(super) awal_restruk: Option<NaiveDate>,
    pub(super) akhir_restruk: Option<NaiveDate>,
}

pub(super) fn text(m: &mut Map<String, Value>, field: &str) -> String {
    match m.remove(field) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub(super) fn opt_text(m: &mut Map<String, Value>, field: &str) -> Option<String> {
    let s = text(m, field);
    if s.is_empty() { None } else { Some(s) }
}

pub(super) type Errors = Vec<(&'static str, String)>;

pub(super) fn opt_i16(
    m: &mut Map<String, Value>,
    field: &'static str,
    errs: &mut Errors,
) -> Option<i16> {
    let raw = match m.remove(field) {
        None | Some(Value::Null) => return None,
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) if s.trim().is_empty() => return None,
        Some(Value::String(s)) => s.trim().to_string(),
        Some(_) => {
            errs.push((field, "harus bilangan bulat".to_string()));
            return None;
        }
    };
    match raw.parse() {
        Ok(n) => Some(n),
        Err(_) => {
            errs.push((field, "harus bilangan bulat".to_string()));
            None
        }
    }
}

pub(super) fn opt_date(
    m: &mut Map<String, Value>,
    field: &'static str,
    errs: &mut Errors,
) -> Option<NaiveDate> {
    let raw = match m.remove(field) {
        None | Some(Value::Null) => return None,
        Some(Value::String(s)) if s.trim().is_empty() => return None,
        Some(Value::String(s)) => s.trim().to_string(),
        Some(_) => {
            errs.push((field, "harus YYYY-MM-DD".to_string()));
            return None;
        }
    };
    match NaiveDate::parse_from_str(&raw, "%Y-%m-%d") {
        Ok(d) => Some(d),
        Err(_) => {
            errs.push((field, "harus YYYY-MM-DD".to_string()));
            None
        }
    }
}

pub(super) fn opt_decimal(
    m: &mut Map<String, Value>,
    field: &'static str,
    errs: &mut Errors,
) -> Option<Decimal> {
    let raw = match m.remove(field) {
        None | Some(Value::Null) => return None,
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) if s.trim().is_empty() => return None,
        Some(Value::String(s)) => s.trim().to_string(),
        Some(_) => {
            errs.push((field, "harus berupa angka".to_string()));
            return None;
        }
    };
    match Decimal::from_str(&raw) {
        Ok(n) => Some(n),
        Err(_) => {
            errs.push((field, "harus berupa angka".to_string()));
            None
        }
    }
}

pub(super) fn parse_body(mut m: Map<String, Value>) -> (CreditCodeInput, Errors) {
    let mut errs = Errors::new();
    let input = CreditCodeInput {
        kategori_debitur: text(&mut m, "kategori_debitur"),
        jenis_kredit: text(&mut m, "jenis_kredit"),
        sifat_kredit: text(&mut m, "sifat_kredit"),
        jenis_penggunaan: text(&mut m, "jenis_penggunaan"),
        orientasi_penggunaan: text(&mut m, "orientasi_penggunaan"),
        sektor_ekonomi: text(&mut m, "sektor_ekonomi"),
        lokasi_proyek: text(&mut m, "lokasi_proyek"),
        nilai_proyek: opt_decimal(&mut m, "nilai_proyek", &mut errs),
        jenis_suku_bunga: text(&mut m, "jenis_suku_bunga"),
        jenis_laporan_agunan: text(&mut m, "jenis_laporan_agunan"),
        skim_akad_kredit: text(&mut m, "skim_akad_kredit"),
        kredit_program: text(&mut m, "kredit_program"),
        golongan_penjamin: text(&mut m, "golongan_penjamin"),
        bmpk: text(&mut m, "bmpk"),
        golongan_nasabah: text(&mut m, "golongan_nasabah"),
        cara_restruk: opt_text(&mut m, "cara_restruk"),
        frekuensi_restruk: opt_i16(&mut m, "frekuensi_restruk", &mut errs),
        awal_restruk: opt_date(&mut m, "awal_restruk", &mut errs),
        akhir_restruk: opt_date(&mut m, "akhir_restruk", &mut errs),
    };
    (input, errs)
}
