//! Profile field parsing, validation, and the region check.

use super::*;

pub fn valid_cif(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn valid_nik(s: &str) -> bool {
    valid_cif(s)
}

pub fn valid_3digit(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn valid_5digit(s: &str) -> bool {
    s.len() == 5 && s.bytes().all(|b| b.is_ascii_digit())
}

pub fn valid_email(s: &str) -> bool {
    let mut parts = s.split('@');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(local), Some(domain), None) => {
            !local.is_empty()
                && !local.contains(char::is_whitespace)
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !domain.contains(char::is_whitespace)
        }
        _ => false,
    }
}

pub fn compute_age(dob: NaiveDate, today: NaiveDate) -> i16 {
    let days = (today - dob).num_days();
    if days < 0 {
        return 0;
    }
    (days as f64 / 365.25).floor() as i16
}

pub fn bad(field: &str, msg: &str) -> ApiError {
    ApiError::validation(format!("{field} {msg}.")).field(field, msg)
}

pub fn text(v: Value, field: &str) -> ApiResult<String> {
    match v {
        Value::String(s) => Ok(s.trim().to_string()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(bad(field, "harus berupa teks")),
    }
}

pub fn req_text(v: Value, field: &str) -> ApiResult<String> {
    let s = text(v, field)?;
    if s.is_empty() {
        return Err(bad(field, "wajib diisi"));
    }
    Ok(s)
}

pub fn req_text_max(v: Value, field: &str, max: usize) -> ApiResult<String> {
    let s = req_text(v, field)?;
    if s.chars().count() > max {
        return Err(bad(field, &format!("maksimal {max} karakter")));
    }
    Ok(s)
}

pub fn nullable_text(v: Value, field: &str, dash_null: bool) -> ApiResult<Option<String>> {
    if v.is_null() {
        return Ok(None);
    }
    let s = text(v, field)?;
    if s.is_empty() || (dash_null && s == "-") {
        return Ok(None);
    }
    Ok(Some(s))
}

pub fn date(v: Value, field: &str) -> ApiResult<NaiveDate> {
    let s = text(v, field)?;
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").map_err(|_| bad(field, "harus YYYY-MM-DD"))
}

pub fn small(v: Value, field: &str) -> ApiResult<i16> {
    let s = match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => return Err(bad(field, "harus bilangan bulat")),
    };
    if let Ok(n) = s.parse::<i16>() {
        return Ok(n);
    }
    match s.parse::<f64>() {
        Ok(f) if f.fract() == 0.0 && f >= i16::MIN as f64 && f <= i16::MAX as f64 => Ok(f as i16),
        _ => Err(bad(field, "harus bilangan bulat")),
    }
}

pub fn nonneg_small(v: Value, field: &str) -> ApiResult<i16> {
    let n = small(v, field)?;
    if n < 0 {
        return Err(bad(field, "tidak boleh negatif"));
    }
    Ok(n)
}

pub fn nullable_nonneg_small(v: Value, field: &str) -> ApiResult<Option<i16>> {
    if v.is_null() {
        return Ok(None);
    }
    Ok(Some(nonneg_small(v, field)?))
}

pub fn nullable_dec(v: Value, field: &str) -> ApiResult<Option<Decimal>> {
    if v.is_null() {
        return Ok(None);
    }
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return Err(bad(field, "harus berupa angka")),
    };
    if s.is_empty() || s == "-" {
        return Ok(None);
    }
    Decimal::from_str(&s)
        .map(Some)
        .map_err(|_| bad(field, "harus berupa angka"))
}

pub fn require_keys(m: &Map<String, Value>, keys: &[&str]) -> ApiResult<()> {
    for k in keys {
        let absent = m
            .get(*k)
            .map(|v| {
                v.is_null()
                    || v.as_str()
                        .map(str::trim)
                        .map(str::is_empty)
                        .unwrap_or(false)
            })
            .unwrap_or(true);
        if absent {
            return Err(bad(k, "wajib diisi"));
        }
    }
    Ok(())
}

pub(super) const REQUIRED_CREATE: [&str; 31] = [
    "nik",
    "nama_sesuai_id",
    "nama_lengkap",
    "nama_panggilan",
    "jenis_id",
    "jenis_kelamin",
    "tempat_lahir",
    "tanggal_lahir",
    "status_perkawinan",
    "agama",
    "pendidikan",
    "hobi",
    "hubungan_dengan_bank",
    "golongan_debitur",
    "rt",
    "rw",
    "kode_provinsi",
    "kode_kabupaten",
    "kode_kecamatan",
    "kode_desa",
    "tahun_tinggal",
    "status_tempat_tinggal",
    "nama_ibu_kandung",
    "kode_sektor_ekonomi",
    "pekerjaan",
    "detail_pekerjaan",
    "lama_bekerja_tahun",
    "tempat_bekerja",
    "alamat_tempat_bekerja",
    "sumber_penghasilan",
    "pisah_harta",
];

pub(super) async fn apply_patch(
    st: &AppState,
    p: &mut Profile,
    mut m: Map<String, Value>,
) -> ApiResult<()> {
    if let Some(v) = m.remove("legacy_cif") {
        p.legacy_cif = nullable_text(v, "legacy_cif", true)?;
    }
    if let Some(v) = m.remove("nik") {
        let s = req_text(v, "nik")?;
        if !valid_nik(&s) {
            return Err(bad("nik", "harus 16 digit"));
        }
        p.nik = s;
    }
    if let Some(v) = m.remove("nama_sesuai_id") {
        p.nama_sesuai_id = req_text_max(v, "nama_sesuai_id", 200)?;
    }
    if let Some(v) = m.remove("nama_lengkap") {
        p.nama_lengkap = Some(req_text_max(v, "nama_lengkap", 200)?);
    }
    if let Some(v) = m.remove("nama_panggilan") {
        p.nama_panggilan = Some(req_text_max(v, "nama_panggilan", 200)?);
    }
    if let Some(v) = m.remove("jenis_id") {
        p.jenis_id = Some(req_text(v, "jenis_id")?);
    }
    if let Some(v) = m.remove("jenis_kelamin") {
        let s = req_text(v, "jenis_kelamin")?;
        if s != "l" && s != "p" {
            return Err(bad("jenis_kelamin", "harus l atau p"));
        }
        p.jenis_kelamin = Some(s);
    }
    if let Some(v) = m.remove("tempat_lahir") {
        p.tempat_lahir = req_text(v, "tempat_lahir")?;
    }
    if let Some(v) = m.remove("tanggal_lahir") {
        let d = date(v, "tanggal_lahir")?;
        if d > Utc::now().date_naive() {
            return Err(bad("tanggal_lahir", "tidak boleh masa depan"));
        }
        p.tanggal_lahir = d;
    }
    if let Some(v) = m.remove("status_perkawinan") {
        p.status_perkawinan = Some(req_text(v, "status_perkawinan")?);
    }
    if let Some(v) = m.remove("agama") {
        p.agama = Some(req_text(v, "agama")?);
    }
    if let Some(v) = m.remove("pendidikan") {
        p.pendidikan = Some(req_text(v, "pendidikan")?);
    }
    if let Some(v) = m.remove("gelar") {
        p.gelar = nullable_text(v, "gelar", false)?;
    }
    if let Some(v) = m.remove("npwp") {
        p.npwp = nullable_text(v, "npwp", true)?;
    }
    if let Some(v) = m.remove("email") {
        let e = nullable_text(v, "email", true)?;
        if let Some(e) = &e
            && !valid_email(e)
        {
            return Err(bad("email", "format salah"));
        }
        p.email = e;
    }
    if let Some(v) = m.remove("hobi") {
        p.hobi = Some(req_text(v, "hobi")?);
    }
    if let Some(v) = m.remove("hubungan_dengan_bank") {
        p.hubungan_dengan_bank = Some(req_text(v, "hubungan_dengan_bank")?);
    }
    if let Some(v) = m.remove("golongan_debitur") {
        p.golongan_debitur = Some(req_text(v, "golongan_debitur")?);
    }
    if let Some(v) = m.remove("jumlah_anak") {
        p.jumlah_anak = nullable_nonneg_small(v, "jumlah_anak")?;
    }
    if let Some(v) = m.remove("jumlah_tanggungan") {
        p.jumlah_tanggungan = nullable_nonneg_small(v, "jumlah_tanggungan")?;
    }
    if let Some(v) = m.remove("alamat") {
        p.alamat = nullable_text(v, "alamat", false)?;
    }
    if let Some(v) = m.remove("rt") {
        let s = req_text(v, "rt")?;
        if !valid_3digit(&s) {
            return Err(bad("rt", "harus tepat 3 digit"));
        }
        p.rt = s;
    }
    if let Some(v) = m.remove("rw") {
        let s = req_text(v, "rw")?;
        if !valid_3digit(&s) {
            return Err(bad("rw", "harus tepat 3 digit"));
        }
        p.rw = s;
    }
    if let Some(v) = m.remove("kode_provinsi") {
        p.kode_provinsi = req_text(v, "kode_provinsi")?;
    }
    if let Some(v) = m.remove("kode_kabupaten") {
        p.kode_kabupaten = req_text(v, "kode_kabupaten")?;
    }
    if let Some(v) = m.remove("kode_kecamatan") {
        p.kode_kecamatan = req_text(v, "kode_kecamatan")?;
    }
    if let Some(v) = m.remove("kode_desa") {
        p.kode_desa = req_text(v, "kode_desa")?;
    }
    if let Some(v) = m.remove("nomor_hp") {
        p.nomor_hp = nullable_text(v, "nomor_hp", false)?;
    }
    if let Some(v) = m.remove("nomor_telepon") {
        p.nomor_telepon = nullable_text(v, "nomor_telepon", false)?;
    }
    if let Some(v) = m.remove("kode_pos") {
        let s = nullable_text(v, "kode_pos", false)?;
        if let Some(s) = &s
            && !valid_5digit(s)
        {
            return Err(bad("kode_pos", "harus 5 digit"));
        }
        p.kode_pos = s;
    }
    if let Some(v) = m.remove("alamat_tempat_tinggal") {
        p.alamat_tempat_tinggal = nullable_text(v, "alamat_tempat_tinggal", false)?;
    }
    if let Some(v) = m.remove("latitude") {
        let d = nullable_dec(v, "latitude")?;
        if let Some(d) = d
            && (d < Decimal::from(-90) || d > Decimal::from(90))
        {
            return Err(bad("latitude", "harus -90..90"));
        }
        p.latitude = d;
    }
    if let Some(v) = m.remove("longitude") {
        let d = nullable_dec(v, "longitude")?;
        if let Some(d) = d
            && (d < Decimal::from(-180) || d > Decimal::from(180))
        {
            return Err(bad("longitude", "harus -180..180"));
        }
        p.longitude = d;
    }
    if let Some(v) = m.remove("tahun_tinggal") {
        p.tahun_tinggal = Some(nonneg_small(v, "tahun_tinggal")?);
    }
    if let Some(v) = m.remove("status_tempat_tinggal") {
        p.status_tempat_tinggal = Some(req_text(v, "status_tempat_tinggal")?);
    }
    if let Some(v) = m.remove("alamat_sebelumnya") {
        p.alamat_sebelumnya = nullable_text(v, "alamat_sebelumnya", false)?;
    }
    if let Some(v) = m.remove("nama_ibu_kandung") {
        p.nama_ibu_kandung = Some(req_text(v, "nama_ibu_kandung")?);
    }
    if let Some(v) = m.remove("kode_sektor_ekonomi") {
        p.kode_sektor_ekonomi = Some(req_text(v, "kode_sektor_ekonomi")?);
    }
    if let Some(v) = m.remove("pekerjaan") {
        p.pekerjaan = Some(req_text(v, "pekerjaan")?);
    }
    if let Some(v) = m.remove("detail_pekerjaan") {
        p.detail_pekerjaan = Some(req_text(v, "detail_pekerjaan")?);
    }
    if let Some(v) = m.remove("lama_bekerja_tahun") {
        p.lama_bekerja_tahun = Some(nonneg_small(v, "lama_bekerja_tahun")?);
    }
    if let Some(v) = m.remove("tempat_bekerja") {
        p.tempat_bekerja = Some(req_text(v, "tempat_bekerja")?);
    }
    if let Some(v) = m.remove("alamat_tempat_bekerja") {
        p.alamat_tempat_bekerja = Some(req_text(v, "alamat_tempat_bekerja")?);
    }
    if let Some(v) = m.remove("sumber_penghasilan") {
        let s = req_text(v, "sumber_penghasilan")?;
        if s != "10" && s != "22" {
            return Err(bad("sumber_penghasilan", "harus 10 atau 22"));
        }
        p.sumber_penghasilan = Some(s);
    }
    if let Some(v) = m.remove("cara_pembelian") {
        p.cara_pembelian = nullable_text(v, "cara_pembelian", false)?;
    }
    if let Some(v) = m.remove("cara_pemasaran") {
        p.cara_pemasaran = nullable_text(v, "cara_pemasaran", false)?;
    }
    if let Some(v) = m.remove("pelanggan") {
        p.pelanggan = nullable_text(v, "pelanggan", false)?;
    }
    if let Some(v) = m.remove("pisah_harta") {
        let s = req_text(v, "pisah_harta")?;
        if s != "y" && s != "n" {
            return Err(bad("pisah_harta", "harus y atau n"));
        }
        p.pisah_harta = s;
    }

    if let Ok(n) = p.pendidikan.as_deref().unwrap_or("").parse::<i16>()
        && (n > 5 && p.gelar.as_deref().map(str::is_empty).unwrap_or(true))
    {
        return Err(bad("gelar", "wajib diisi bila pendidikan > 5"));
    }

    check_region(st, p).await
}

pub(super) async fn check_region(st: &AppState, p: &Profile) -> ApiResult<()> {
    let (province, regency_province, district_regency, village_district): (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT (SELECT kode FROM ref_provinsi WHERE kode=$1),
                (SELECT kode_provinsi FROM ref_kabupaten WHERE kode=$2),
                (SELECT kode_kabupaten FROM ref_kecamatan WHERE kode=$3),
                (SELECT kode_kecamatan FROM ref_desa WHERE kode=$4)",
    )
    .bind(&p.kode_provinsi)
    .bind(&p.kode_kabupaten)
    .bind(&p.kode_kecamatan)
    .bind(&p.kode_desa)
    .fetch_one(&st.pool)
    .await?;

    if province.is_none() {
        return Err(bad("kode_provinsi", "tidak ditemukan"));
    }
    match regency_province {
        None => return Err(bad("kode_kabupaten", "tidak ditemukan")),
        Some(k) if k != p.kode_provinsi => {
            return Err(bad("kode_kabupaten", "bukan bagian dari kode_provinsi"));
        }
        _ => {}
    }
    match district_regency {
        None => return Err(bad("kode_kecamatan", "tidak ditemukan")),
        Some(k) if k != p.kode_kabupaten => {
            return Err(bad("kode_kecamatan", "bukan bagian dari kode_kabupaten"));
        }
        _ => {}
    }
    match village_district {
        None => return Err(bad("kode_desa", "tidak ditemukan")),
        Some(k) if k != p.kode_kecamatan => {
            return Err(bad("kode_desa", "bukan bagian dari kode_kecamatan"));
        }
        _ => {}
    }
    Ok(())
}
