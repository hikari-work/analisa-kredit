//! Sandi row load and response mapping.

use super::*;

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct CreditCodeRow {
    pub(super) kategori_debitur: String,
    pub(super) jenis_kredit: String,
    pub(super) sifat_kredit: String,
    pub(super) jenis_penggunaan: String,
    pub(super) orientasi_penggunaan: String,
    pub(super) sektor_ekonomi: String,
    pub(super) lokasi_proyek: String,
    pub(super) nilai_proyek: Decimal,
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
    pub(super) updated_at: DateTime<Utc>,
    pub(super) updated_by: Option<Uuid>,
}

pub(super) const SELECT_CREDIT_CODE: &str = "\
SELECT kategori_debitur, jenis_kredit, sifat_kredit, jenis_penggunaan, orientasi_penggunaan,
       sektor_ekonomi, lokasi_proyek, nilai_proyek, jenis_suku_bunga, jenis_laporan_agunan,
       skim_akad_kredit, kredit_program, golongan_penjamin, bmpk, golongan_nasabah,
       cara_restruk, frekuensi_restruk, awal_restruk, akhir_restruk, updated_at, updated_by
  FROM sandi_kredit WHERE id_kredit=$1";

pub(super) async fn load_credit_code<'e, E>(
    ex: E,
    credit_id: &str,
) -> Result<Option<CreditCodeRow>, sqlx::Error>
where
    E: sqlx::PgExecutor<'e>,
{
    sqlx::query_as::<_, CreditCodeRow>(SELECT_CREDIT_CODE)
        .bind(credit_id)
        .fetch_optional(ex)
        .await
}

pub(super) async fn ensure_credit(st: &AppState, credit_id: &str) -> ApiResult<()> {
    let exists: Option<(i32,)> =
        sqlx::query_as("SELECT 1 FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL")
            .bind(credit_id)
            .fetch_optional(&st.pool)
            .await?;
    exists
        .map(|_| ())
        .ok_or_else(|| ApiError::not_found("Permohonan tidak ditemukan."))
}

#[derive(Serialize)]
pub(super) struct CreditCodeResponse {
    pub(super) exists: bool,
    pub(super) id_kredit: String,
    pub(super) kategori_debitur: Option<String>,
    pub(super) jenis_kredit: Option<String>,
    pub(super) sifat_kredit: Option<String>,
    pub(super) jenis_penggunaan: Option<String>,
    pub(super) orientasi_penggunaan: Option<String>,
    pub(super) sektor_ekonomi: Option<String>,
    pub(super) lokasi_proyek: Option<String>,
    pub(super) nilai_proyek: Decimal,
    pub(super) jenis_suku_bunga: Option<String>,
    pub(super) jenis_laporan_agunan: Option<String>,
    pub(super) skim_akad_kredit: Option<String>,
    pub(super) kredit_program: Option<String>,
    pub(super) golongan_penjamin: Option<String>,
    pub(super) bmpk: Option<String>,
    pub(super) golongan_nasabah: Option<String>,
    pub(super) cara_restruk: Option<String>,
    pub(super) frekuensi_restruk: Option<i16>,
    pub(super) awal_restruk: Option<NaiveDate>,
    pub(super) akhir_restruk: Option<NaiveDate>,
    pub(super) updated_at: Option<DateTime<Utc>>,
    pub(super) updated_by: Option<Uuid>,
}

impl CreditCodeResponse {
    pub(super) fn new(credit_id: &str, row: Option<CreditCodeRow>) -> Self {
        match row {
            None => Self {
                exists: false,
                id_kredit: credit_id.to_string(),
                kategori_debitur: None,
                jenis_kredit: None,
                sifat_kredit: None,
                jenis_penggunaan: None,
                orientasi_penggunaan: None,
                sektor_ekonomi: None,
                lokasi_proyek: None,
                nilai_proyek: Decimal::ZERO,
                jenis_suku_bunga: None,
                jenis_laporan_agunan: None,
                skim_akad_kredit: None,
                kredit_program: None,
                golongan_penjamin: None,
                bmpk: None,
                golongan_nasabah: None,
                cara_restruk: None,
                frekuensi_restruk: None,
                awal_restruk: None,
                akhir_restruk: None,
                updated_at: None,
                updated_by: None,
            },
            Some(r) => Self {
                exists: true,
                id_kredit: credit_id.to_string(),
                kategori_debitur: Some(r.kategori_debitur),
                jenis_kredit: Some(r.jenis_kredit),
                sifat_kredit: Some(r.sifat_kredit),
                jenis_penggunaan: Some(r.jenis_penggunaan),
                orientasi_penggunaan: Some(r.orientasi_penggunaan),
                sektor_ekonomi: Some(r.sektor_ekonomi),
                lokasi_proyek: Some(r.lokasi_proyek),
                nilai_proyek: r.nilai_proyek,
                jenis_suku_bunga: Some(r.jenis_suku_bunga),
                jenis_laporan_agunan: Some(if r.jenis_laporan_agunan == "9" {
                    "19".to_string()
                } else {
                    r.jenis_laporan_agunan
                }),
                skim_akad_kredit: Some(r.skim_akad_kredit),
                kredit_program: Some(r.kredit_program),
                golongan_penjamin: Some(r.golongan_penjamin),
                bmpk: Some(r.bmpk),
                golongan_nasabah: Some(r.golongan_nasabah),
                cara_restruk: r.cara_restruk,
                frekuensi_restruk: r.frekuensi_restruk,
                awal_restruk: r.awal_restruk,
                akhir_restruk: r.akhir_restruk,
                updated_at: Some(r.updated_at),
                updated_by: r.updated_by,
            },
        }
    }
}

pub(super) const UPSERT: &str = "\
INSERT INTO sandi_kredit (id_kredit, kategori_debitur, jenis_kredit, sifat_kredit,
    jenis_penggunaan, orientasi_penggunaan, sektor_ekonomi, lokasi_proyek, nilai_proyek,
    jenis_suku_bunga, jenis_laporan_agunan, skim_akad_kredit, kredit_program,
    golongan_penjamin, bmpk, golongan_nasabah, cara_restruk, frekuensi_restruk,
    awal_restruk, akhir_restruk, updated_by)
VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)
ON CONFLICT (id_kredit) DO UPDATE SET
    kategori_debitur=EXCLUDED.kategori_debitur,
    jenis_kredit=EXCLUDED.jenis_kredit,
    sifat_kredit=EXCLUDED.sifat_kredit,
    jenis_penggunaan=EXCLUDED.jenis_penggunaan,
    orientasi_penggunaan=EXCLUDED.orientasi_penggunaan,
    sektor_ekonomi=EXCLUDED.sektor_ekonomi,
    lokasi_proyek=EXCLUDED.lokasi_proyek,
    nilai_proyek=EXCLUDED.nilai_proyek,
    jenis_suku_bunga=EXCLUDED.jenis_suku_bunga,
    jenis_laporan_agunan=EXCLUDED.jenis_laporan_agunan,
    skim_akad_kredit=EXCLUDED.skim_akad_kredit,
    kredit_program=EXCLUDED.kredit_program,
    golongan_penjamin=EXCLUDED.golongan_penjamin,
    bmpk=EXCLUDED.bmpk,
    golongan_nasabah=EXCLUDED.golongan_nasabah,
    cara_restruk=EXCLUDED.cara_restruk,
    frekuensi_restruk=EXCLUDED.frekuensi_restruk,
    awal_restruk=EXCLUDED.awal_restruk,
    akhir_restruk=EXCLUDED.akhir_restruk,
    updated_by=EXCLUDED.updated_by";
