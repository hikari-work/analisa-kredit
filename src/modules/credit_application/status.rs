//! PRM-7.

use super::*;

pub(super) async fn update_status(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<CreditApplication>> {
    let target = body
        .get("status")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if target.is_empty() {
        return Err(bad("status", "wajib diisi"));
    }
    let target = target.to_string();
    if !valid_status(&target) {
        return Err(bad("status", "tidak dikenal"));
    }
    match target.as_str() {
        "PERSETUJUAN_KOMITE" | "REALISASI" => user.require_role(&[
            "KEPALA_CABANG",
            "KEPALA_WILAYAH",
            "DIREKTUR_BISNIS",
            "DIREKTUR_UTAMA",
            "KOMITE",
        ])?,
        "DITOLAK" | "BATAL" => user.require_role(&["AO"])?,
        _ => {}
    }

    let mut p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;

    let reason = body
        .get("alasan")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if matches!(target.as_str(), "DITOLAK" | "BATAL") && reason.is_none() {
        return Err(bad("alasan", "wajib diisi"));
    }
    if !is_legal_transition(&p.status, &target) {
        return Err(ApiError::conflict(format!(
            "Transisi {} -> {} tidak diizinkan.",
            p.status, target
        )));
    }
    if target == "REALISASI" {
        if p.realisasi.is_none() {
            return Err(bad("realisasi", "wajib diisi sebelum realisasi"));
        }
        if p.jatuh_tempo.is_none() {
            return Err(bad("jatuh_tempo", "wajib diisi sebelum realisasi"));
        }
        if p.nomor_persetujuan_kredit.is_none() {
            return Err(bad(
                "nomor_persetujuan_kredit",
                "wajib diisi sebelum realisasi",
            ));
        }
    }

    let from = p.status.clone();
    p.status = target.clone();
    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    write_update(&mut tx, &p).await?;
    if target == "REALISASI" {
        sqlx::query(
            "UPDATE komite_putusan SET status='REALIZED', decided_at=now() WHERE id_kredit=$1",
        )
        .bind(&p.id_kredit)
        .execute(&mut *tx)
        .await?;
    }
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "STATUS_CHANGE",
        "PERMOHONAN_KREDIT",
        Some(&p.id_kredit),
        Some(json!({"dari": from, "ke": target, "alasan": reason})),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(load(&st, &id).await?))
}
