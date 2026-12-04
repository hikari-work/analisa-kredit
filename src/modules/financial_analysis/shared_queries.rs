//! DB reads shared by several handlers.

use super::*;

pub(super) const HEADER_SQL: &str = "SELECT a.id, a.cif, d.nama_sesuai_id AS nama_debitur,
        a.id_kredit, a.jenis_repayment, a.periode_laporan, a.tahun, a.catatan,
        a.status, a.finalized_at, a.created_at, a.updated_at
   FROM analisa_keuangan a
   JOIN debitur d ON d.cif = a.cif
  WHERE a.deleted_at IS NULL AND a.id = $1";

pub(super) const BALANCE_SHEET_SQL: &str =
    "SELECT aktiva_kas, aktiva_simpanan_di_bank, aktiva_piutang, aktiva_persediaan,
        aktiva_lainnya, aktiva_aset_tetap, aktiva_aset_tetap_penyusutan,
        pasiva_hutang_usaha, pasiva_hutang_bank, pasiva_modal,
        pasiva_rugi_laba_tahun_sebelumnya
   FROM neraca WHERE analisa_id=$1";

pub(super) const AGG_SQL: &str = "SELECT
        COALESCE(SUM(i.nominal) FILTER (WHERE i.jenis='PENDAPATAN' AND i.kelompok='USAHA'), 0) AS pendapatan_usaha,
        COALESCE(SUM(i.nominal) FILTER (WHERE i.jenis='PENDAPATAN' AND i.kelompok='LAINNYA'), 0) AS pendapatan_lainnya,
        COALESCE(SUM(i.nominal) FILTER (WHERE i.jenis='BIAYA' AND i.kelompok='USAHA'), 0) AS biaya_usaha,
        COALESCE(SUM(i.nominal) FILTER (WHERE i.jenis='BIAYA' AND i.kelompok='RUMAH_TANGGA'), 0) AS biaya_rumah_tangga,
        COALESCE((SELECT pajak FROM laba_rugi WHERE analisa_id=$1), 0) AS pajak
   FROM laba_rugi_item i WHERE i.analisa_id=$1";

pub(super) const CAPACITY_SQL: &str = "SELECT analisa_id, total_angsuran_bulanan, angsuran_tahunan,
        laba_bersih, penyusutan, kapasitas_tahunan, rasio, status, dihitung_at
   FROM repayment_capacity WHERE analisa_id=$1";

pub(super) async fn aggregate(pool: &PgPool, id: i64) -> ApiResult<AggRow> {
    Ok(sqlx::query_as::<_, AggRow>(AGG_SQL)
        .bind(id)
        .fetch_one(pool)
        .await?)
}

pub(super) async fn fetch(pool: &PgPool, id: i64) -> ApiResult<AnalysisView> {
    let header = sqlx::query_as::<_, HeaderRow>(HEADER_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Analisa keuangan tidak ditemukan."))?;

    let balance_sheet = sqlx::query_as::<_, BalanceSheetRow>(BALANCE_SHEET_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await?;

    let agg = aggregate(pool, id).await?;
    let items = sqlx::query_as::<_, ItemRow>(
        "SELECT id, jenis, kelompok, coa1, keterangan, nominal
           FROM laba_rugi_item WHERE analisa_id=$1 ORDER BY jenis, kelompok, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let income_statement = build_income_statement(id, &agg, items);

    let balance_sheet =
        balance_sheet.map(|n| compute_balance_sheet(id, &n, income_statement.laba_bersih));
    let capacity = sqlx::query_as::<_, CapacityView>(CAPACITY_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let (total_assets, total_liabilities, difference) = match &balance_sheet {
        Some(n) => (n.aktiva.total, n.pasiva.total, n.selisih),
        None => Default::default(),
    };

    Ok(AnalysisView {
        header: header.into(),
        neraca: balance_sheet,
        laba_bersih: income_statement.laba_bersih,
        laba_rugi: income_statement,
        repayment_capacity: capacity,
        aktiva_total: total_assets,
        pasiva_total: total_liabilities,
        selisih: difference,
    })
}
