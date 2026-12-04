//! SLIK request parsing and validation.

use super::*;

pub(super) mod dec_ser {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::ToPrimitive;
    use serde::Serializer;

    pub fn serialize<S: Serializer>(d: &Decimal, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(d.to_f64().unwrap_or(0.0))
    }
}

pub(super) fn dec_field(s: &str) -> Option<Decimal> {
    let t = s.trim();
    if t.is_empty() {
        return Some(Decimal::ZERO);
    }
    t.parse::<Decimal>()
        .ok()
        .or_else(|| crate::shared::money::parse_rupiah(t).ok())
}

pub(super) struct SlikInput {
    pub(super) status_milik: &'static str,
    pub(super) nama_pemilik: String,
    pub(super) kode_ljk: String,
    pub(super) nomor_pinjaman: Option<String>,
    pub(super) sistem_angsuran: Option<&'static str>,
    pub(super) jangka_waktu: Option<i16>,
    pub(super) kualitas: &'static str,
    pub(super) jenis_penggunaan: Option<&'static str>,
    pub(super) plafon: Decimal,
    pub(super) bakidebet: Decimal,
    pub(super) tunggakan_bunga: Decimal,
    pub(super) tunggakan_pokok: Decimal,
    pub(super) total_angsuran: Decimal,
    pub(super) status_permohonan: &'static str,
    pub(super) digabung: bool,
    pub(super) keterangan: Option<String>,
}

pub(super) fn validate(i: &SlikInput, has_credit: bool) -> ApiResult<()> {
    let n = i.nama_pemilik.chars().count();
    if n == 0 || n > 200 {
        return Err(bad("nama_pemilik", "panjang 1..200 karakter"));
    }
    if is_npl(i.kualitas)
        && i.keterangan
            .as_deref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
    {
        return Err(bad(
            "keterangan",
            "wajib diisi untuk Kurang Lancar/Diragukan/Macet",
        ));
    }
    if i.digabung && !has_credit {
        return Err(bad("digabung", "butuh id_kredit"));
    }
    if let Some(term) = i.jangka_waktu
        && term < 0
    {
        return Err(bad("jangka_waktu", "tidak boleh negatif"));
    }
    let max = Decimal::from(crate::shared::money::MAX_MONEY);
    for (field, v) in [
        ("plafon", i.plafon),
        ("bakidebet", i.bakidebet),
        ("tunggakan_bunga", i.tunggakan_bunga),
        ("tunggakan_pokok", i.tunggakan_pokok),
        ("total_angsuran", i.total_angsuran),
    ] {
        if v < Decimal::ZERO {
            return Err(bad(field, "tidak boleh negatif"));
        }
        if v > max {
            return Err(bad(field, "di luar batas"));
        }
    }
    Ok(())
}

pub(super) fn obj(body: &Value) -> ApiResult<Map<String, Value>> {
    body.as_object()
        .cloned()
        .ok_or_else(|| bad("body", "harus objek"))
}

pub(super) fn opt_text(m: &mut Map<String, Value>, key: &str) -> ApiResult<Option<String>> {
    match m.remove(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim().to_string();
            Ok(if t.is_empty() { None } else { Some(t) })
        }
        Some(Value::Number(n)) => Ok(Some(n.to_string())),
        Some(_) => Err(bad(key, "harus teks")),
    }
}

pub(super) fn opt_enum(
    m: &mut Map<String, Value>,
    key: &str,
    table: &[(&'static str, &'static str)],
) -> ApiResult<Option<&'static str>> {
    match opt_text(m, key)? {
        None => Ok(None),
        Some(s) => norm_enum(&s, table)
            .map(Some)
            .ok_or_else(|| bad(key, "nilai tidak dikenal")),
    }
}

pub(super) fn req_enum(
    m: &mut Map<String, Value>,
    key: &str,
    table: &[(&'static str, &'static str)],
) -> ApiResult<&'static str> {
    opt_enum(m, key, table)?.ok_or_else(|| bad(key, "wajib diisi"))
}

pub(super) fn opt_i16(m: &mut Map<String, Value>, key: &str) -> ApiResult<Option<i16>> {
    match m.remove(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_i64()
            .and_then(|x| i16::try_from(x).ok())
            .map(Some)
            .ok_or_else(|| bad(key, "harus bilangan bulat")),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Ok(None)
            } else {
                t.parse::<i16>()
                    .map(Some)
                    .map_err(|_| bad(key, "harus bilangan bulat"))
            }
        }
        Some(_) => Err(bad(key, "harus bilangan bulat")),
    }
}

pub(super) fn money(m: &mut Map<String, Value>, key: &str) -> ApiResult<Decimal> {
    match m.remove(key) {
        None | Some(Value::Null) => Ok(Decimal::ZERO),
        Some(Value::Number(n)) => n
            .to_string()
            .parse::<Decimal>()
            .map_err(|_| bad(key, "harus angka")),
        Some(Value::String(s)) => dec_field(&s).ok_or_else(|| bad(key, "harus angka")),
        Some(_) => Err(bad(key, "harus angka")),
    }
}

pub(super) fn opt_bool(m: &mut Map<String, Value>, key: &str) -> ApiResult<bool> {
    match m.remove(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(b),
        Some(Value::String(s)) => bool_str(&s).ok_or_else(|| bad(key, "harus boolean (y/n)")),
        Some(_) => Err(bad(key, "harus boolean")),
    }
}

pub(super) fn fields(m: &mut Map<String, Value>) -> ApiResult<SlikInput> {
    Ok(SlikInput {
        status_milik: req_enum(m, "status_milik", OWNERSHIP_STATUS)?,
        nama_pemilik: opt_text(m, "nama_pemilik")?
            .ok_or_else(|| bad("nama_pemilik", "wajib diisi"))?,
        kode_ljk: opt_text(m, "kode_ljk")?.ok_or_else(|| bad("kode_ljk", "wajib diisi"))?,
        nomor_pinjaman: opt_text(m, "nomor_pinjaman")?,
        sistem_angsuran: opt_enum(m, "sistem_angsuran", INSTALLMENT_SYSTEM)?,
        jangka_waktu: opt_i16(m, "jangka_waktu")?,
        kualitas: req_enum(m, "kualitas", QUALITY)?,
        jenis_penggunaan: opt_enum(m, "jenis_penggunaan", USAGE_KIND)?,
        plafon: money(m, "plafon")?,
        bakidebet: money(m, "bakidebet")?,
        tunggakan_bunga: money(m, "tunggakan_bunga")?,
        tunggakan_pokok: money(m, "tunggakan_pokok")?,
        total_angsuran: money(m, "total_angsuran")?,
        status_permohonan: req_enum(m, "status_permohonan", APPLICATION_STATUS)?,
        digabung: opt_bool(m, "digabung")?,
        keterangan: opt_text(m, "keterangan")?,
    })
}

pub(super) fn reject_unknown(m: &Map<String, Value>) -> ApiResult<()> {
    match m.keys().next() {
        Some(k) => Err(bad(k, "field tidak dikenal")),
        None => Ok(()),
    }
}

pub(super) fn create_body(body: &Value) -> ApiResult<(String, SlikInput)> {
    let mut m = obj(body)?;
    let credit_id =
        opt_text(&mut m, "id_kredit")?.ok_or_else(|| bad("id_kredit", "wajib diisi"))?;
    let input = fields(&mut m)?;
    reject_unknown(&m)?;
    Ok((credit_id, input))
}

pub(super) fn update_body(body: &Value) -> ApiResult<SlikInput> {
    let mut m = obj(body)?;
    for k in ["id_kredit", "id_debitur", "cif"] {
        if m.contains_key(k) {
            return Err(bad(k, "tidak dapat diubah"));
        }
    }
    let input = fields(&mut m)?;
    reject_unknown(&m)?;
    Ok(input)
}
