//! Debitur profile row, its column list, and its read/write queries.

use super::*;

pub(super) const PROFILE_COLS: &str = "cif, nik, legacy_cif, nama_sesuai_id, nama_lengkap, nama_panggilan, \
     jenis_id, jenis_kelamin, tempat_lahir, tanggal_lahir, umur, status_perkawinan, agama, \
     pendidikan, gelar, npwp, email, hobi, hubungan_dengan_bank, golongan_debitur, jumlah_anak, \
     jumlah_tanggungan, alamat, rt, rw, kode_provinsi, kode_kabupaten, kode_kecamatan, kode_desa, \
     nomor_hp, nomor_telepon, kode_pos, alamat_tempat_tinggal, latitude, longitude, tahun_tinggal, \
     status_tempat_tinggal, alamat_sebelumnya, nama_ibu_kandung, kode_sektor_ekonomi, pekerjaan, \
     detail_pekerjaan, lama_bekerja_tahun, tempat_bekerja, alamat_tempat_bekerja, \
     sumber_penghasilan, penghasilan_kotor, penghasilan_bersih, cara_pembelian, cara_pemasaran, \
     pelanggan, pisah_harta, updated_at";

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct Profile {
    pub(super) cif: String,
    pub(super) nik: String,
    pub(super) legacy_cif: Option<String>,
    pub(super) nama_sesuai_id: String,
    pub(super) nama_lengkap: Option<String>,
    pub(super) nama_panggilan: Option<String>,
    #[serde(serialize_with = "num_opt")]
    pub(super) jenis_id: Option<String>,
    pub(super) jenis_kelamin: Option<String>,
    pub(super) tempat_lahir: String,
    pub(super) tanggal_lahir: NaiveDate,
    pub(super) umur: Option<i16>,
    #[serde(serialize_with = "num_opt")]
    pub(super) status_perkawinan: Option<String>,
    #[serde(serialize_with = "num_opt")]
    pub(super) agama: Option<String>,
    #[serde(serialize_with = "num_opt")]
    pub(super) pendidikan: Option<String>,
    pub(super) gelar: Option<String>,
    pub(super) npwp: Option<String>,
    pub(super) email: Option<String>,
    pub(super) hobi: Option<String>,
    pub(super) hubungan_dengan_bank: Option<String>,
    pub(super) golongan_debitur: Option<String>,
    pub(super) jumlah_anak: Option<i16>,
    pub(super) jumlah_tanggungan: Option<i16>,
    pub(super) alamat: Option<String>,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) kode_provinsi: String,
    pub(super) kode_kabupaten: String,
    pub(super) kode_kecamatan: String,
    pub(super) kode_desa: String,
    pub(super) nomor_hp: Option<String>,
    pub(super) nomor_telepon: Option<String>,
    pub(super) kode_pos: Option<String>,
    pub(super) alamat_tempat_tinggal: Option<String>,
    #[serde(serialize_with = "dec_opt")]
    pub(super) latitude: Option<Decimal>,
    #[serde(serialize_with = "dec_opt")]
    pub(super) longitude: Option<Decimal>,
    pub(super) tahun_tinggal: Option<i16>,
    #[serde(serialize_with = "num_opt")]
    pub(super) status_tempat_tinggal: Option<String>,
    pub(super) alamat_sebelumnya: Option<String>,
    pub(super) nama_ibu_kandung: Option<String>,
    pub(super) kode_sektor_ekonomi: Option<String>,
    pub(super) pekerjaan: Option<String>,
    pub(super) detail_pekerjaan: Option<String>,
    pub(super) lama_bekerja_tahun: Option<i16>,
    pub(super) tempat_bekerja: Option<String>,
    pub(super) alamat_tempat_bekerja: Option<String>,
    pub(super) sumber_penghasilan: Option<String>,
    #[serde(serialize_with = "dec_opt")]
    pub(super) penghasilan_kotor: Option<Decimal>,
    #[serde(serialize_with = "dec_opt")]
    pub(super) penghasilan_bersih: Option<Decimal>,
    pub(super) cara_pembelian: Option<String>,
    pub(super) cara_pemasaran: Option<String>,
    pub(super) pelanggan: Option<String>,
    pub(super) pisah_harta: String,
    pub(super) updated_at: DateTime<Utc>,
}

pub fn num_opt<S: Serializer>(v: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    match v.as_deref().and_then(|x| x.parse::<i16>().ok()) {
        Some(n) => s.serialize_some(&n),
        None => s.serialize_none(),
    }
}

pub fn num_str<S: Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
    match v.parse::<i16>() {
        Ok(n) => s.serialize_i16(n),
        Err(_) => s.serialize_str(v),
    }
}

pub fn dec_opt<S: Serializer>(v: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
    match v.as_ref().and_then(|d| d.to_f64()) {
        Some(f) => s.serialize_some(&f),
        None => s.serialize_none(),
    }
}

pub(super) fn blank_profile() -> Profile {
    Profile {
        cif: String::new(),
        nik: String::new(),
        legacy_cif: None,
        nama_sesuai_id: String::new(),
        nama_lengkap: None,
        nama_panggilan: None,
        jenis_id: None,
        jenis_kelamin: None,
        tempat_lahir: String::new(),
        tanggal_lahir: NaiveDate::from_ymd_opt(1970, 1, 1).unwrap(),
        umur: None,
        status_perkawinan: None,
        agama: None,
        pendidikan: None,
        gelar: None,
        npwp: None,
        email: None,
        hobi: None,
        hubungan_dengan_bank: None,
        golongan_debitur: None,
        jumlah_anak: None,
        jumlah_tanggungan: None,
        alamat: None,
        rt: String::new(),
        rw: String::new(),
        kode_provinsi: String::new(),
        kode_kabupaten: String::new(),
        kode_kecamatan: String::new(),
        kode_desa: String::new(),
        nomor_hp: None,
        nomor_telepon: None,
        kode_pos: None,
        alamat_tempat_tinggal: None,
        latitude: None,
        longitude: None,
        tahun_tinggal: None,
        status_tempat_tinggal: None,
        alamat_sebelumnya: None,
        nama_ibu_kandung: None,
        kode_sektor_ekonomi: None,
        pekerjaan: None,
        detail_pekerjaan: None,
        lama_bekerja_tahun: None,
        tempat_bekerja: None,
        alamat_tempat_bekerja: None,
        sumber_penghasilan: None,
        penghasilan_kotor: None,
        penghasilan_bersih: None,
        cara_pembelian: None,
        cara_pemasaran: None,
        pelanggan: None,
        pisah_harta: "n".into(),
        updated_at: Utc::now(),
    }
}

pub(super) async fn fetch_profile(st: &AppState, cif: &str) -> ApiResult<Profile> {
    let sql = format!("SELECT {PROFILE_COLS} FROM debitur WHERE cif=$1");
    let mut p: Profile = sqlx::query_as(&sql).bind(cif).fetch_one(&st.pool).await?;
    p.umur = Some(compute_age(p.tanggal_lahir, Utc::now().date_naive()));
    Ok(p)
}

pub(super) async fn write_profile(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Profile,
    actor: uuid::Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE debitur SET
           legacy_cif=$2, nama_sesuai_id=$3, nama_lengkap=$4, nama_panggilan=$5,
           jenis_id=$6, jenis_kelamin=$7, tempat_lahir=$8, tanggal_lahir=$9, umur=$10,
           status_perkawinan=$11, agama=$12, pendidikan=$13, gelar=$14, npwp=$15, email=$16,
           hobi=$17, hubungan_dengan_bank=$18, golongan_debitur=$19, jumlah_anak=$20,
           jumlah_tanggungan=$21, alamat=$22, rt=$23, rw=$24, kode_provinsi=$25,
           kode_kabupaten=$26, kode_kecamatan=$27, kode_desa=$28, nomor_hp=$29,
           nomor_telepon=$30, kode_pos=$31, alamat_tempat_tinggal=$32, latitude=$33,
           longitude=$34, tahun_tinggal=$35, status_tempat_tinggal=$36, alamat_sebelumnya=$37,
           nama_ibu_kandung=$38, kode_sektor_ekonomi=$39, pekerjaan=$40, detail_pekerjaan=$41,
           lama_bekerja_tahun=$42, tempat_bekerja=$43, alamat_tempat_bekerja=$44,
           sumber_penghasilan=$45, penghasilan_kotor=$46, penghasilan_bersih=$47,
           cara_pembelian=$48, cara_pemasaran=$49, pelanggan=$50, pisah_harta=$51, updated_by=$52,
           nik=$53
         WHERE cif=$1",
    )
    .bind(&p.cif)
    .bind(p.legacy_cif.as_deref())
    .bind(&p.nama_sesuai_id)
    .bind(p.nama_lengkap.as_deref())
    .bind(p.nama_panggilan.as_deref())
    .bind(p.jenis_id.as_deref())
    .bind(p.jenis_kelamin.as_deref())
    .bind(&p.tempat_lahir)
    .bind(p.tanggal_lahir)
    .bind(p.umur)
    .bind(p.status_perkawinan.as_deref())
    .bind(p.agama.as_deref())
    .bind(p.pendidikan.as_deref())
    .bind(p.gelar.as_deref())
    .bind(p.npwp.as_deref())
    .bind(p.email.as_deref())
    .bind(p.hobi.as_deref())
    .bind(p.hubungan_dengan_bank.as_deref())
    .bind(p.golongan_debitur.as_deref())
    .bind(p.jumlah_anak)
    .bind(p.jumlah_tanggungan)
    .bind(p.alamat.as_deref())
    .bind(&p.rt)
    .bind(&p.rw)
    .bind(&p.kode_provinsi)
    .bind(&p.kode_kabupaten)
    .bind(&p.kode_kecamatan)
    .bind(&p.kode_desa)
    .bind(p.nomor_hp.as_deref())
    .bind(p.nomor_telepon.as_deref())
    .bind(p.kode_pos.as_deref())
    .bind(p.alamat_tempat_tinggal.as_deref())
    .bind(p.latitude)
    .bind(p.longitude)
    .bind(p.tahun_tinggal)
    .bind(p.status_tempat_tinggal.as_deref())
    .bind(p.alamat_sebelumnya.as_deref())
    .bind(p.nama_ibu_kandung.as_deref())
    .bind(p.kode_sektor_ekonomi.as_deref())
    .bind(p.pekerjaan.as_deref())
    .bind(p.detail_pekerjaan.as_deref())
    .bind(p.lama_bekerja_tahun)
    .bind(p.tempat_bekerja.as_deref())
    .bind(p.alamat_tempat_bekerja.as_deref())
    .bind(p.sumber_penghasilan.as_deref())
    .bind(p.penghasilan_kotor)
    .bind(p.penghasilan_bersih)
    .bind(p.cara_pembelian.as_deref())
    .bind(p.cara_pemasaran.as_deref())
    .bind(p.pelanggan.as_deref())
    .bind(&p.pisah_harta)
    .bind(actor)
    .bind(&p.nik)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn insert_profile(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    p: &Profile,
    actor: uuid::Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO debitur (
           cif, legacy_cif, nama_sesuai_id, nama_lengkap, nama_panggilan, jenis_id,
           jenis_kelamin, tempat_lahir, tanggal_lahir, umur, status_perkawinan, agama,
           pendidikan, gelar, npwp, email, hobi, hubungan_dengan_bank, golongan_debitur,
           jumlah_anak, jumlah_tanggungan, alamat, rt, rw, kode_provinsi, kode_kabupaten,
           kode_kecamatan, kode_desa, nomor_hp, nomor_telepon, kode_pos,
           alamat_tempat_tinggal, latitude, longitude, tahun_tinggal, status_tempat_tinggal,
           alamat_sebelumnya, nama_ibu_kandung, kode_sektor_ekonomi, pekerjaan,
           detail_pekerjaan, lama_bekerja_tahun, tempat_bekerja, alamat_tempat_bekerja,
           sumber_penghasilan, penghasilan_kotor, penghasilan_bersih, cara_pembelian,
           cara_pemasaran, pelanggan, pisah_harta, updated_by, nik
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,
                   $21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,
                   $39,$40,$41,$42,$43,$44,$45,$46,$47,$48,$49,$50,$51,$52,$53)",
    )
    .bind(&p.cif)
    .bind(p.legacy_cif.as_deref())
    .bind(&p.nama_sesuai_id)
    .bind(p.nama_lengkap.as_deref())
    .bind(p.nama_panggilan.as_deref())
    .bind(p.jenis_id.as_deref())
    .bind(p.jenis_kelamin.as_deref())
    .bind(&p.tempat_lahir)
    .bind(p.tanggal_lahir)
    .bind(p.umur)
    .bind(p.status_perkawinan.as_deref())
    .bind(p.agama.as_deref())
    .bind(p.pendidikan.as_deref())
    .bind(p.gelar.as_deref())
    .bind(p.npwp.as_deref())
    .bind(p.email.as_deref())
    .bind(p.hobi.as_deref())
    .bind(p.hubungan_dengan_bank.as_deref())
    .bind(p.golongan_debitur.as_deref())
    .bind(p.jumlah_anak)
    .bind(p.jumlah_tanggungan)
    .bind(p.alamat.as_deref())
    .bind(&p.rt)
    .bind(&p.rw)
    .bind(&p.kode_provinsi)
    .bind(&p.kode_kabupaten)
    .bind(&p.kode_kecamatan)
    .bind(&p.kode_desa)
    .bind(p.nomor_hp.as_deref())
    .bind(p.nomor_telepon.as_deref())
    .bind(p.kode_pos.as_deref())
    .bind(p.alamat_tempat_tinggal.as_deref())
    .bind(p.latitude)
    .bind(p.longitude)
    .bind(p.tahun_tinggal)
    .bind(p.status_tempat_tinggal.as_deref())
    .bind(p.alamat_sebelumnya.as_deref())
    .bind(p.nama_ibu_kandung.as_deref())
    .bind(p.kode_sektor_ekonomi.as_deref())
    .bind(p.pekerjaan.as_deref())
    .bind(p.detail_pekerjaan.as_deref())
    .bind(p.lama_bekerja_tahun)
    .bind(p.tempat_bekerja.as_deref())
    .bind(p.alamat_tempat_bekerja.as_deref())
    .bind(p.sumber_penghasilan.as_deref())
    .bind(p.penghasilan_kotor)
    .bind(p.penghasilan_bersih)
    .bind(p.cara_pembelian.as_deref())
    .bind(p.cara_pemasaran.as_deref())
    .bind(p.pelanggan.as_deref())
    .bind(&p.pisah_harta)
    .bind(actor)
    .bind(&p.nik)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn ensure_debtor(st: &AppState, cif: &str) -> ApiResult<()> {
    let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur WHERE cif=$1")
        .bind(cif)
        .fetch_optional(&st.pool)
        .await?;
    row.map(|_| ())
        .ok_or_else(|| ApiError::not_found("Debitur tidak ditemukan."))
}
