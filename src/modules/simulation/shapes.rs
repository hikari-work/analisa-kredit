//! Response shapes.

use super::*;

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) no: i32,
    pub(super) tanggal: NaiveDate,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) pokok: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) bunga: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) saldo: Decimal,
}

#[derive(Serialize)]
pub(super) struct Schedule {
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) jumlah_kredit: Decimal,
    pub(super) jangka_waktu: i32,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) suku_bunga: Decimal,
    pub(super) sistem_angsuran: String,
    pub(super) tanggal_realisasi: NaiveDate,
    #[serde(serialize_with = "dec_ser::serialize_option")]
    pub(super) angsuran_per_bulan: Option<Decimal>,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_bunga: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub(super) total_pembayaran: Decimal,
    pub(super) hasil: Vec<Row>,
}

#[derive(Serialize)]
pub(super) struct SaveResponse {
    pub(super) id: Uuid,
    pub(super) created_at: DateTime<Utc>,
    #[serde(flatten)]
    pub(super) jadwal: Schedule,
}
