//! Response shapes.

use super::*;

#[derive(Serialize)]
pub struct Row {
    pub no: i32,
    pub tanggal: NaiveDate,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub pokok: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub bunga: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub total: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub saldo: Decimal,
}

#[derive(Serialize)]
pub struct Schedule {
    #[serde(serialize_with = "dec_ser::serialize")]
    pub jumlah_kredit: Decimal,
    pub jangka_waktu: i32,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub suku_bunga: Decimal,
    pub sistem_angsuran: String,
    pub tanggal_realisasi: NaiveDate,
    #[serde(serialize_with = "dec_ser::serialize_option")]
    pub angsuran_per_bulan: Option<Decimal>,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub total_bunga: Decimal,
    #[serde(serialize_with = "dec_ser::serialize")]
    pub total_pembayaran: Decimal,
    pub hasil: Vec<Row>,
}

#[derive(Serialize)]
pub struct SaveResponse {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    #[serde(flatten)]
    pub jadwal: Schedule,
}
