//! Permohonan model: row shape, column lists, load/write, and audit diff.

use super::*;

pub(super) const COLS: &str = "id_kredit, cif, kode_kantor, status_pinjaman, kredit_ke, fasilitas_ke, \
     tanggal_ajuan, sistem_angsuran, nominal_ajuan, tipe_kredit, harga_pertanggungan, \
     jenis_penggunaan, tujuan_penggunaan, plafon, jangka_waktu, suku_bunga, provisi, \
     nominal_provisi, realisasi, jatuh_tempo, biaya_administrasi, angsuran_bunga, angsuran_pokok, \
     jumlah_angsuran, ao, angsuran_via, nomor_rekening, nomor_unit, tanggal_pensiun, kode_linkage, \
     kode_obligor, agunan_ltv, sumber_dana_pelunasan, asuransi_jiwa, pengadilan_negeri, kewenangan, \
     nomor_persetujuan_kredit, tanggal_persetujuan_kredit, status, created_at, updated_at";

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub(super) struct CreditApplication {
    pub(super) id_kredit: String,
    pub(super) cif: String,
    pub(super) kode_kantor: String,
    pub(super) status_pinjaman: i16,
    pub(super) kredit_ke: i16,
    pub(super) fasilitas_ke: i16,
    pub(super) tanggal_ajuan: NaiveDate,
    pub(super) sistem_angsuran: String,
    #[serde(serialize_with = "dec")]
    pub(super) nominal_ajuan: Decimal,
    pub(super) tipe_kredit: i16,
    #[serde(serialize_with = "dec_opt")]
    pub(super) harga_pertanggungan: Option<Decimal>,
    pub(super) jenis_penggunaan: i16,
    pub(super) tujuan_penggunaan: String,
    #[serde(serialize_with = "dec")]
    pub(super) plafon: Decimal,
    pub(super) jangka_waktu: i16,
    #[serde(serialize_with = "dec")]
    pub(super) suku_bunga: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) provisi: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) nominal_provisi: Decimal,
    pub(super) realisasi: Option<NaiveDate>,
    pub(super) jatuh_tempo: Option<NaiveDate>,
    #[serde(serialize_with = "dec")]
    pub(super) biaya_administrasi: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) angsuran_bunga: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) angsuran_pokok: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) jumlah_angsuran: Decimal,
    pub(super) ao: String,
    pub(super) angsuran_via: i16,
    pub(super) nomor_rekening: Option<String>,
    pub(super) nomor_unit: Option<String>,
    pub(super) tanggal_pensiun: Option<NaiveDate>,
    pub(super) kode_linkage: Option<String>,
    pub(super) kode_obligor: Option<String>,
    pub(super) agunan_ltv: Option<i16>,
    pub(super) sumber_dana_pelunasan: Option<String>,
    pub(super) asuransi_jiwa: i16,
    pub(super) pengadilan_negeri: Option<String>,
    pub(super) kewenangan: i16,
    pub(super) nomor_persetujuan_kredit: Option<String>,
    pub(super) tanggal_persetujuan_kredit: Option<NaiveDate>,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct Summary {
    pub(super) id_kredit: String,
    pub(super) cif: String,
    pub(super) kode_kantor: String,
    pub(super) status: String,
    pub(super) status_pinjaman: i16,
    pub(super) sistem_angsuran: String,
    #[serde(serialize_with = "dec")]
    pub(super) nominal_ajuan: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) plafon: Decimal,
    pub(super) jangka_waktu: i16,
    #[serde(serialize_with = "dec")]
    pub(super) suku_bunga: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) provisi: Decimal,
    #[serde(serialize_with = "dec")]
    pub(super) nominal_provisi: Decimal,
    pub(super) kewenangan: i16,
    pub(super) tanggal_ajuan: NaiveDate,
    pub(super) realisasi: Option<NaiveDate>,
    pub(super) jatuh_tempo: Option<NaiveDate>,
}

pub(super) const DEVIATION_COLS: &str = "id, id_kredit, penyimpangan, ketentuan, dasar_pertimbangan, urut, \
     created_at, updated_at";

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct Deviation {
    pub(super) id: i64,
    pub(super) id_kredit: String,
    pub(super) penyimpangan: String,
    pub(super) ketentuan: String,
    pub(super) dasar_pertimbangan: String,
    pub(super) urut: i16,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

pub(super) fn blank() -> CreditApplication {
    CreditApplication {
        id_kredit: String::new(),
        cif: String::new(),
        kode_kantor: String::new(),
        status_pinjaman: 0,
        kredit_ke: 0,
        fasilitas_ke: 0,
        tanggal_ajuan: Utc::now().date_naive(),
        sistem_angsuran: String::new(),
        nominal_ajuan: Decimal::ZERO,
        tipe_kredit: 0,
        harga_pertanggungan: None,
        jenis_penggunaan: 0,
        tujuan_penggunaan: String::new(),
        plafon: Decimal::ZERO,
        jangka_waktu: 0,
        suku_bunga: Decimal::ZERO,
        provisi: Decimal::ZERO,
        nominal_provisi: Decimal::ZERO,
        realisasi: None,
        jatuh_tempo: None,
        biaya_administrasi: Decimal::ZERO,
        angsuran_bunga: Decimal::ZERO,
        angsuran_pokok: Decimal::ZERO,
        jumlah_angsuran: Decimal::ZERO,
        ao: String::new(),
        angsuran_via: 0,
        nomor_rekening: None,
        nomor_unit: None,
        tanggal_pensiun: None,
        kode_linkage: None,
        kode_obligor: None,
        agunan_ltv: None,
        sumber_dana_pelunasan: None,
        asuransi_jiwa: 0,
        pengadilan_negeri: None,
        kewenangan: 0,
        nomor_persetujuan_kredit: None,
        tanggal_persetujuan_kredit: None,
        status: "DRAFT".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

pub(super) async fn load(st: &AppState, id: &str) -> ApiResult<CreditApplication> {
    let sql =
        format!("SELECT {COLS} FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL");
    sqlx::query_as::<_, CreditApplication>(&sql)
        .bind(id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Permohonan tidak ditemukan."))
}

pub(super) async fn ensure_debtor(st: &AppState, cif: &str) -> ApiResult<()> {
    let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM debitur WHERE cif=$1")
        .bind(cif)
        .fetch_optional(&st.pool)
        .await?;
    row.map(|_| ())
        .ok_or_else(|| ApiError::not_found("Debitur tidak ditemukan."))
}

pub(super) async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    p: &CreditApplication,
    actor: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO permohonan_kredit (
           id_kredit, cif, kode_kantor, status_pinjaman, kredit_ke, fasilitas_ke, tanggal_ajuan,
           sistem_angsuran, nominal_ajuan, tipe_kredit, harga_pertanggungan, jenis_penggunaan,
           tujuan_penggunaan, plafon, jangka_waktu, suku_bunga, provisi, nominal_provisi,
           realisasi, jatuh_tempo, biaya_administrasi, angsuran_bunga, angsuran_pokok, ao,
           angsuran_via, nomor_rekening, nomor_unit, tanggal_pensiun, kode_linkage, kode_obligor,
           agunan_ltv, sumber_dana_pelunasan, asuransi_jiwa, pengadilan_negeri, kewenangan,
           nomor_persetujuan_kredit, tanggal_persetujuan_kredit, status, created_by
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,
                   $21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31,$32,$33,$34,$35,$36,$37,$38,$39)",
    )
    .bind(&p.id_kredit)
    .bind(&p.cif)
    .bind(&p.kode_kantor)
    .bind(p.status_pinjaman)
    .bind(p.kredit_ke)
    .bind(p.fasilitas_ke)
    .bind(p.tanggal_ajuan)
    .bind(&p.sistem_angsuran)
    .bind(p.nominal_ajuan)
    .bind(p.tipe_kredit)
    .bind(p.harga_pertanggungan)
    .bind(p.jenis_penggunaan)
    .bind(&p.tujuan_penggunaan)
    .bind(p.plafon)
    .bind(p.jangka_waktu)
    .bind(p.suku_bunga)
    .bind(p.provisi)
    .bind(p.nominal_provisi)
    .bind(p.realisasi)
    .bind(p.jatuh_tempo)
    .bind(p.biaya_administrasi)
    .bind(p.angsuran_bunga)
    .bind(p.angsuran_pokok)
    .bind(&p.ao)
    .bind(p.angsuran_via)
    .bind(p.nomor_rekening.as_deref())
    .bind(p.nomor_unit.as_deref())
    .bind(p.tanggal_pensiun)
    .bind(p.kode_linkage.as_deref())
    .bind(p.kode_obligor.as_deref())
    .bind(p.agunan_ltv)
    .bind(p.sumber_dana_pelunasan.as_deref())
    .bind(p.asuransi_jiwa)
    .bind(p.pengadilan_negeri.as_deref())
    .bind(p.kewenangan)
    .bind(p.nomor_persetujuan_kredit.as_deref())
    .bind(p.tanggal_persetujuan_kredit)
    .bind(&p.status)
    .bind(actor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn write_update(
    tx: &mut Transaction<'_, Postgres>,
    p: &CreditApplication,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE permohonan_kredit SET
           cif=$2, status_pinjaman=$3, kredit_ke=$4, fasilitas_ke=$5, sistem_angsuran=$6,
           nominal_ajuan=$7, tipe_kredit=$8, harga_pertanggungan=$9, jenis_penggunaan=$10,
           tujuan_penggunaan=$11, plafon=$12, jangka_waktu=$13, suku_bunga=$14, provisi=$15,
           nominal_provisi=$16, realisasi=$17, jatuh_tempo=$18, biaya_administrasi=$19,
           angsuran_bunga=$20, angsuran_pokok=$21, ao=$22, angsuran_via=$23, nomor_rekening=$24,
           nomor_unit=$25, tanggal_pensiun=$26, kode_linkage=$27, kode_obligor=$28,
           agunan_ltv=$29, sumber_dana_pelunasan=$30, asuransi_jiwa=$31, pengadilan_negeri=$32,
           kewenangan=$33, nomor_persetujuan_kredit=$34, tanggal_persetujuan_kredit=$35,
           status=$36
         WHERE id_kredit=$1 AND deleted_at IS NULL",
    )
    .bind(&p.id_kredit)
    .bind(&p.cif)
    .bind(p.status_pinjaman)
    .bind(p.kredit_ke)
    .bind(p.fasilitas_ke)
    .bind(&p.sistem_angsuran)
    .bind(p.nominal_ajuan)
    .bind(p.tipe_kredit)
    .bind(p.harga_pertanggungan)
    .bind(p.jenis_penggunaan)
    .bind(&p.tujuan_penggunaan)
    .bind(p.plafon)
    .bind(p.jangka_waktu)
    .bind(p.suku_bunga)
    .bind(p.provisi)
    .bind(p.nominal_provisi)
    .bind(p.realisasi)
    .bind(p.jatuh_tempo)
    .bind(p.biaya_administrasi)
    .bind(p.angsuran_bunga)
    .bind(p.angsuran_pokok)
    .bind(&p.ao)
    .bind(p.angsuran_via)
    .bind(p.nomor_rekening.as_deref())
    .bind(p.nomor_unit.as_deref())
    .bind(p.tanggal_pensiun)
    .bind(p.kode_linkage.as_deref())
    .bind(p.kode_obligor.as_deref())
    .bind(p.agunan_ltv)
    .bind(p.sumber_dana_pelunasan.as_deref())
    .bind(p.asuransi_jiwa)
    .bind(p.pengadilan_negeri.as_deref())
    .bind(p.kewenangan)
    .bind(p.nomor_persetujuan_kredit.as_deref())
    .bind(p.tanggal_persetujuan_kredit)
    .bind(&p.status)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) fn diff(before: &CreditApplication, after: &CreditApplication) -> Value {
    let (Ok(Value::Object(a)), Ok(Value::Object(b))) =
        (serde_json::to_value(before), serde_json::to_value(after))
    else {
        return Value::Null;
    };
    let mut out = Map::new();
    for (k, v) in &b {
        if a.get(k) != Some(v) {
            out.insert(k.clone(), json!({"dari": a.get(k), "ke": v}));
        }
    }
    Value::Object(out)
}
