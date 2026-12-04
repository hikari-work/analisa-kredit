//! Pure computation: laba bersih, neraca, capacity.

use super::*;

pub(super) fn net_profit(a: &AggRow) -> Decimal {
    a.pendapatan_usaha + a.pendapatan_lainnya - a.biaya_usaha - a.biaya_rumah_tangga - a.pajak
}

pub(super) fn build_income_statement(
    id: i64,
    a: &AggRow,
    items: Vec<ItemRow>,
) -> IncomeStatementView {
    let total_revenue = a.pendapatan_usaha + a.pendapatan_lainnya;
    let total_expense = a.biaya_usaha + a.biaya_rumah_tangga;
    let gross_profit = total_revenue - total_expense;
    IncomeStatementView {
        analisa_id: id,
        pajak: a.pajak,
        pendapatan_usaha: a.pendapatan_usaha,
        pendapatan_lainnya: a.pendapatan_lainnya,
        pendapatan_total: total_revenue,
        biaya_usaha: a.biaya_usaha,
        biaya_rumah_tangga: a.biaya_rumah_tangga,
        biaya_total: total_expense,
        laba_kotor: gross_profit,
        laba_bersih: gross_profit - a.pajak,
        items,
    }
}

pub(super) fn compute_balance_sheet(
    analysis_id: i64,
    n: &BalanceSheetRow,
    net_profit: Decimal,
) -> BalanceSheetView {
    let current_total = n.aktiva_kas
        + n.aktiva_simpanan_di_bank
        + n.aktiva_piutang
        + n.aktiva_persediaan
        + n.aktiva_lainnya;
    let fixed_asset_total = n.aktiva_aset_tetap - n.aktiva_aset_tetap_penyusutan;
    let total_assets = current_total + fixed_asset_total;

    let total_debt = n.pasiva_hutang_usaha + n.pasiva_hutang_bank;
    let total_equity = n.pasiva_modal + n.pasiva_rugi_laba_tahun_sebelumnya + net_profit;
    let total_liabilities = total_debt + total_equity;

    let difference = total_assets - total_liabilities;
    let warning = if difference.is_zero() {
        None
    } else {
        Some(format!(
            "Neraca tidak seimbang: selisih {difference}. Periksa input aktiva/pasiva."
        ))
    };

    BalanceSheetView {
        analisa_id: analysis_id,
        aktiva: Assets {
            kas: n.aktiva_kas,
            simpanan_di_bank: n.aktiva_simpanan_di_bank,
            piutang: n.aktiva_piutang,
            persediaan: n.aktiva_persediaan,
            lainnya: n.aktiva_lainnya,
            lancar_total: current_total,
            aset_tetap: n.aktiva_aset_tetap,
            penyusutan: n.aktiva_aset_tetap_penyusutan,
            aset_tetap_total: fixed_asset_total,
            total: total_assets,
        },
        pasiva: Liabilities {
            hutang_usaha: n.pasiva_hutang_usaha,
            hutang_bank: n.pasiva_hutang_bank,
            total_hutang: total_debt,
            modal: n.pasiva_modal,
            rugi_laba_tahun_sebelumnya: n.pasiva_rugi_laba_tahun_sebelumnya,
            laba_rugi_tahun_berjalan: net_profit,
            total_modal: total_equity,
            total: total_liabilities,
        },
        selisih: difference,
        warning,
    }
}

pub(super) struct CapacityCalc {
    pub(super) total_angsuran_bulanan: Decimal,
    pub(super) angsuran_tahunan: Decimal,
    pub(super) laba_bersih: Decimal,
    pub(super) penyusutan: Decimal,
    pub(super) kapasitas_tahunan: Decimal,
    pub(super) rasio: Option<Decimal>,
    pub(super) status: &'static str,
}

pub(super) fn compute_capacity(
    net_profit: Decimal,
    depreciation: Decimal,
    monthly_installment: Decimal,
) -> CapacityCalc {
    let annual_capacity = net_profit + depreciation;
    let annual_installment = (monthly_installment * Decimal::from(12)).round_dp(2);
    let (ratio, status) = if annual_installment.is_zero() {
        (None, "TIDAK_DIHITUNG")
    } else {
        let r = (annual_capacity / annual_installment)
            .round_dp(4)
            .max(Decimal::ZERO)
            .min(Decimal::new(9_999_999_999, 4));
        (
            Some(r),
            if r >= Decimal::ONE {
                "MEMADAI"
            } else {
                "TIDAK_MEMADAI"
            },
        )
    };
    CapacityCalc {
        total_angsuran_bulanan: monthly_installment,
        angsuran_tahunan: annual_installment,
        laba_bersih: net_profit,
        penyusutan: depreciation,
        kapasitas_tahunan: annual_capacity,
        rasio: ratio,
        status,
    }
}
