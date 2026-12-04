//! AKU-8: upsert neraca.

use super::*;

#[derive(Deserialize)]
pub(super) struct BalanceSheetBody {
    pub(super) aktiva_kas: Option<Decimal>,
    pub(super) aktiva_simpanan_di_bank: Option<Decimal>,
    pub(super) aktiva_piutang: Option<Decimal>,
    pub(super) aktiva_persediaan: Option<Decimal>,
    pub(super) aktiva_lainnya: Option<Decimal>,
    pub(super) aktiva_aset_tetap: Option<Decimal>,
    pub(super) aktiva_aset_tetap_penyusutan: Option<Decimal>,
    pub(super) pasiva_hutang_usaha: Option<Decimal>,
    pub(super) pasiva_hutang_bank: Option<Decimal>,
    pub(super) pasiva_modal: Option<Decimal>,
    pub(super) pasiva_rugi_laba_tahun_sebelumnya: Option<Decimal>,
}

pub(super) async fn put_balance_sheet(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<BalanceSheetBody>,
) -> ApiResult<Json<BalanceSheetView>> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    let n = BalanceSheetRow {
        aktiva_kas: required_money(body.aktiva_kas, "aktiva_kas")?,
        aktiva_simpanan_di_bank: required_money(
            body.aktiva_simpanan_di_bank,
            "aktiva_simpanan_di_bank",
        )?,
        aktiva_piutang: required_money(body.aktiva_piutang, "aktiva_piutang")?,
        aktiva_persediaan: required_money(body.aktiva_persediaan, "aktiva_persediaan")?,
        aktiva_lainnya: required_money(body.aktiva_lainnya, "aktiva_lainnya")?,
        aktiva_aset_tetap: required_money(body.aktiva_aset_tetap, "aktiva_aset_tetap")?,
        aktiva_aset_tetap_penyusutan: required_money(
            body.aktiva_aset_tetap_penyusutan,
            "aktiva_aset_tetap_penyusutan",
        )?,
        pasiva_hutang_usaha: required_money(body.pasiva_hutang_usaha, "pasiva_hutang_usaha")?,
        pasiva_hutang_bank: required_money(body.pasiva_hutang_bank, "pasiva_hutang_bank")?,
        pasiva_modal: required_money(body.pasiva_modal, "pasiva_modal")?,
        pasiva_rugi_laba_tahun_sebelumnya: required_money(
            body.pasiva_rugi_laba_tahun_sebelumnya,
            "pasiva_rugi_laba_tahun_sebelumnya",
        )?,
    };

    for (v, f) in [
        (n.aktiva_kas, "aktiva_kas"),
        (n.aktiva_simpanan_di_bank, "aktiva_simpanan_di_bank"),
        (n.aktiva_piutang, "aktiva_piutang"),
        (n.aktiva_persediaan, "aktiva_persediaan"),
        (n.aktiva_lainnya, "aktiva_lainnya"),
        (n.aktiva_aset_tetap, "aktiva_aset_tetap"),
        (
            n.aktiva_aset_tetap_penyusutan,
            "aktiva_aset_tetap_penyusutan",
        ),
        (n.pasiva_hutang_usaha, "pasiva_hutang_usaha"),
        (n.pasiva_hutang_bank, "pasiva_hutang_bank"),
    ] {
        reject_negative(v, f)?;
    }
    if n.aktiva_aset_tetap_penyusutan > n.aktiva_aset_tetap {
        return Err(
            ApiError::unprocessable("Penyusutan tidak boleh melebihi aset tetap.")
                .field("aktiva_aset_tetap_penyusutan", "melebihi aset tetap"),
        );
    }

    let mut tx = st.pool.begin().await?;
    let status = lock_header(&mut tx, id).await?;
    ensure_draft(&status)?;

    sqlx::query(
        "INSERT INTO neraca (analisa_id, aktiva_kas, aktiva_simpanan_di_bank, aktiva_piutang,
                aktiva_persediaan, aktiva_lainnya, aktiva_aset_tetap,
                aktiva_aset_tetap_penyusutan, pasiva_hutang_usaha, pasiva_hutang_bank,
                pasiva_modal, pasiva_rugi_laba_tahun_sebelumnya)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
         ON CONFLICT (analisa_id) DO UPDATE SET
                aktiva_kas=EXCLUDED.aktiva_kas,
                aktiva_simpanan_di_bank=EXCLUDED.aktiva_simpanan_di_bank,
                aktiva_piutang=EXCLUDED.aktiva_piutang,
                aktiva_persediaan=EXCLUDED.aktiva_persediaan,
                aktiva_lainnya=EXCLUDED.aktiva_lainnya,
                aktiva_aset_tetap=EXCLUDED.aktiva_aset_tetap,
                aktiva_aset_tetap_penyusutan=EXCLUDED.aktiva_aset_tetap_penyusutan,
                pasiva_hutang_usaha=EXCLUDED.pasiva_hutang_usaha,
                pasiva_hutang_bank=EXCLUDED.pasiva_hutang_bank,
                pasiva_modal=EXCLUDED.pasiva_modal,
                pasiva_rugi_laba_tahun_sebelumnya=EXCLUDED.pasiva_rugi_laba_tahun_sebelumnya,
                updated_at=now()",
    )
    .bind(id)
    .bind(n.aktiva_kas)
    .bind(n.aktiva_simpanan_di_bank)
    .bind(n.aktiva_piutang)
    .bind(n.aktiva_persediaan)
    .bind(n.aktiva_lainnya)
    .bind(n.aktiva_aset_tetap)
    .bind(n.aktiva_aset_tetap_penyusutan)
    .bind(n.pasiva_hutang_usaha)
    .bind(n.pasiva_hutang_bank)
    .bind(n.pasiva_modal)
    .bind(n.pasiva_rugi_laba_tahun_sebelumnya)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO laba_rugi (analisa_id) VALUES ($1) ON CONFLICT (analisa_id) DO NOTHING",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "neraca",
        Some(&id.to_string()),
        Some(json!({"after": {
            "aktiva_kas": n.aktiva_kas,
            "aktiva_simpanan_di_bank": n.aktiva_simpanan_di_bank,
            "aktiva_piutang": n.aktiva_piutang,
            "aktiva_persediaan": n.aktiva_persediaan,
            "aktiva_lainnya": n.aktiva_lainnya,
            "aktiva_aset_tetap": n.aktiva_aset_tetap,
            "aktiva_aset_tetap_penyusutan": n.aktiva_aset_tetap_penyusutan,
            "pasiva_hutang_usaha": n.pasiva_hutang_usaha,
            "pasiva_hutang_bank": n.pasiva_hutang_bank,
            "pasiva_modal": n.pasiva_modal,
            "pasiva_rugi_laba_tahun_sebelumnya": n.pasiva_rugi_laba_tahun_sebelumnya
        }})),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    let agg = aggregate(&st.pool, id).await?;
    Ok(Json(compute_balance_sheet(id, &n, net_profit(&agg))))
}
