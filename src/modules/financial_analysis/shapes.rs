//! Response shapes.

use super::*;

#[derive(sqlx::FromRow)]
pub struct HeaderRow {
    pub id: i64,
    pub cif: String,
    pub nama_debitur: String,
    pub id_kredit: Option<String>,
    pub jenis_repayment: String,
    pub periode_laporan: String,
    pub tahun: Option<i16>,
    pub catatan: Option<String>,
    pub status: String,
    pub finalized_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Header {
    pub id: i64,
    pub cif: String,
    pub nama_debitur: String,
    pub id_kredit: Option<String>,
    pub jenis_repayment: String,
    pub jenis_repayment_label: String,
    pub periode_laporan: String,
    pub periode_laporan_label: String,
    pub tahun: Option<i16>,
    pub catatan: Option<String>,
    pub status: String,
    pub finalized_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<HeaderRow> for Header {
    fn from(r: HeaderRow) -> Self {
        let repayment_kind = kind_code(&r.jenis_repayment)
            .unwrap_or_default()
            .to_string();
        let report_period = period_code(&r.periode_laporan)
            .unwrap_or_default()
            .to_string();
        Self {
            id: r.id,
            cif: r.cif,
            nama_debitur: r.nama_debitur,
            id_kredit: r.id_kredit,
            jenis_repayment: repayment_kind,
            jenis_repayment_label: r.jenis_repayment,
            periode_laporan: report_period,
            periode_laporan_label: r.periode_laporan,
            tahun: r.tahun,
            catatan: r.catatan,
            status: r.status,
            finalized_at: r.finalized_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow, Clone, Copy)]
pub struct BalanceSheetRow {
    pub aktiva_kas: Decimal,
    pub aktiva_simpanan_di_bank: Decimal,
    pub aktiva_piutang: Decimal,
    pub aktiva_persediaan: Decimal,
    pub aktiva_lainnya: Decimal,
    pub aktiva_aset_tetap: Decimal,
    pub aktiva_aset_tetap_penyusutan: Decimal,
    pub pasiva_hutang_usaha: Decimal,
    pub pasiva_hutang_bank: Decimal,
    pub pasiva_modal: Decimal,
    pub pasiva_rugi_laba_tahun_sebelumnya: Decimal,
}

#[derive(Serialize)]
pub struct Assets {
    pub kas: Decimal,
    pub simpanan_di_bank: Decimal,
    pub piutang: Decimal,
    pub persediaan: Decimal,
    pub lainnya: Decimal,
    pub lancar_total: Decimal,
    pub aset_tetap: Decimal,
    pub penyusutan: Decimal,
    pub aset_tetap_total: Decimal,
    pub total: Decimal,
}

#[derive(Serialize)]
pub struct Liabilities {
    pub hutang_usaha: Decimal,
    pub hutang_bank: Decimal,
    pub total_hutang: Decimal,
    pub modal: Decimal,
    pub rugi_laba_tahun_sebelumnya: Decimal,
    pub laba_rugi_tahun_berjalan: Decimal,
    pub total_modal: Decimal,
    pub total: Decimal,
}

#[derive(Serialize)]
pub struct BalanceSheetView {
    pub analisa_id: i64,
    pub aktiva: Assets,
    pub pasiva: Liabilities,
    pub selisih: Decimal,
    pub warning: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct AggRow {
    pub pendapatan_usaha: Decimal,
    pub pendapatan_lainnya: Decimal,
    pub biaya_usaha: Decimal,
    pub biaya_rumah_tangga: Decimal,
    pub pajak: Decimal,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct ItemRow {
    pub id: i64,
    pub jenis: String,
    pub kelompok: String,
    pub coa1: String,
    pub keterangan: String,
    pub nominal: Decimal,
}

#[derive(Serialize)]
pub struct IncomeStatementView {
    pub analisa_id: i64,
    pub pajak: Decimal,
    pub pendapatan_usaha: Decimal,
    pub pendapatan_lainnya: Decimal,
    pub pendapatan_total: Decimal,
    pub biaya_usaha: Decimal,
    pub biaya_rumah_tangga: Decimal,
    pub biaya_total: Decimal,
    pub laba_kotor: Decimal,
    pub laba_bersih: Decimal,
    pub items: Vec<ItemRow>,
}

#[derive(sqlx::FromRow, Serialize)]
pub struct CapacityView {
    pub analisa_id: i64,
    pub total_angsuran_bulanan: Decimal,
    pub angsuran_tahunan: Decimal,
    pub laba_bersih: Decimal,
    pub penyusutan: Decimal,
    pub kapasitas_tahunan: Decimal,
    pub rasio: Option<Decimal>,
    pub status: String,
    pub dihitung_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct AnalysisView {
    #[serde(flatten)]
    pub header: Header,
    pub neraca: Option<BalanceSheetView>,
    pub laba_rugi: IncomeStatementView,
    pub repayment_capacity: Option<CapacityView>,
    pub aktiva_total: Decimal,
    pub pasiva_total: Decimal,
    pub selisih: Decimal,
    pub laba_bersih: Decimal,
}
