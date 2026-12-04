//! Response shapes.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct HeaderRow {
    pub(super) id: i64,
    pub(super) cif: String,
    pub(super) nama_debitur: String,
    pub(super) id_kredit: Option<String>,
    pub(super) jenis_repayment: String,
    pub(super) periode_laporan: String,
    pub(super) tahun: Option<i16>,
    pub(super) catatan: Option<String>,
    pub(super) status: String,
    pub(super) finalized_at: Option<DateTime<Utc>>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct Header {
    pub(super) id: i64,
    pub(super) cif: String,
    pub(super) nama_debitur: String,
    pub(super) id_kredit: Option<String>,
    pub(super) jenis_repayment: String,
    pub(super) jenis_repayment_label: String,
    pub(super) periode_laporan: String,
    pub(super) periode_laporan_label: String,
    pub(super) tahun: Option<i16>,
    pub(super) catatan: Option<String>,
    pub(super) status: String,
    pub(super) finalized_at: Option<DateTime<Utc>>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) updated_at: DateTime<Utc>,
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
pub(super) struct BalanceSheetRow {
    pub(super) aktiva_kas: Decimal,
    pub(super) aktiva_simpanan_di_bank: Decimal,
    pub(super) aktiva_piutang: Decimal,
    pub(super) aktiva_persediaan: Decimal,
    pub(super) aktiva_lainnya: Decimal,
    pub(super) aktiva_aset_tetap: Decimal,
    pub(super) aktiva_aset_tetap_penyusutan: Decimal,
    pub(super) pasiva_hutang_usaha: Decimal,
    pub(super) pasiva_hutang_bank: Decimal,
    pub(super) pasiva_modal: Decimal,
    pub(super) pasiva_rugi_laba_tahun_sebelumnya: Decimal,
}

#[derive(Serialize)]
pub(super) struct Assets {
    pub(super) kas: Decimal,
    pub(super) simpanan_di_bank: Decimal,
    pub(super) piutang: Decimal,
    pub(super) persediaan: Decimal,
    pub(super) lainnya: Decimal,
    pub(super) lancar_total: Decimal,
    pub(super) aset_tetap: Decimal,
    pub(super) penyusutan: Decimal,
    pub(super) aset_tetap_total: Decimal,
    pub(super) total: Decimal,
}

#[derive(Serialize)]
pub(super) struct Liabilities {
    pub(super) hutang_usaha: Decimal,
    pub(super) hutang_bank: Decimal,
    pub(super) total_hutang: Decimal,
    pub(super) modal: Decimal,
    pub(super) rugi_laba_tahun_sebelumnya: Decimal,
    pub(super) laba_rugi_tahun_berjalan: Decimal,
    pub(super) total_modal: Decimal,
    pub(super) total: Decimal,
}

#[derive(Serialize)]
pub(super) struct BalanceSheetView {
    pub(super) analisa_id: i64,
    pub(super) aktiva: Assets,
    pub(super) pasiva: Liabilities,
    pub(super) selisih: Decimal,
    pub(super) warning: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct AggRow {
    pub(super) pendapatan_usaha: Decimal,
    pub(super) pendapatan_lainnya: Decimal,
    pub(super) biaya_usaha: Decimal,
    pub(super) biaya_rumah_tangga: Decimal,
    pub(super) pajak: Decimal,
}

#[derive(sqlx::FromRow, Serialize)]
pub(super) struct ItemRow {
    pub(super) id: i64,
    pub(super) jenis: String,
    pub(super) kelompok: String,
    pub(super) coa1: String,
    pub(super) keterangan: String,
    pub(super) nominal: Decimal,
}

#[derive(Serialize)]
pub(super) struct IncomeStatementView {
    pub(super) analisa_id: i64,
    pub(super) pajak: Decimal,
    pub(super) pendapatan_usaha: Decimal,
    pub(super) pendapatan_lainnya: Decimal,
    pub(super) pendapatan_total: Decimal,
    pub(super) biaya_usaha: Decimal,
    pub(super) biaya_rumah_tangga: Decimal,
    pub(super) biaya_total: Decimal,
    pub(super) laba_kotor: Decimal,
    pub(super) laba_bersih: Decimal,
    pub(super) items: Vec<ItemRow>,
}

#[derive(sqlx::FromRow, Serialize)]
pub(super) struct CapacityView {
    pub(super) analisa_id: i64,
    pub(super) total_angsuran_bulanan: Decimal,
    pub(super) angsuran_tahunan: Decimal,
    pub(super) laba_bersih: Decimal,
    pub(super) penyusutan: Decimal,
    pub(super) kapasitas_tahunan: Decimal,
    pub(super) rasio: Option<Decimal>,
    pub(super) status: String,
    pub(super) dihitung_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct AnalysisView {
    #[serde(flatten)]
    pub(super) header: Header,
    pub(super) neraca: Option<BalanceSheetView>,
    pub(super) laba_rugi: IncomeStatementView,
    pub(super) repayment_capacity: Option<CapacityView>,
    pub(super) aktiva_total: Decimal,
    pub(super) pasiva_total: Decimal,
    pub(super) selisih: Decimal,
    pub(super) laba_bersih: Decimal,
}
