//! PRM-4: patch.

use super::*;

pub(super) async fn patch(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<CreditApplication>> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;

    const COMPUTED: [&str; 7] = [
        "id_kredit",
        "tanggal_ajuan",
        "nominal_provisi",
        "angsuran_bunga",
        "angsuran_pokok",
        "jumlah_angsuran",
        "jatuh_tempo",
    ];
    for k in COMPUTED {
        if body.contains_key(k) {
            return Err(bad(k, "tidak dapat diubah"));
        }
    }

    let old = load(&st, &id).await?;
    ensure_scope(&user, &old.kode_kantor)?;
    if matches!(old.status.as_str(), "REALISASI" | "DITOLAK" | "BATAL") {
        let reason = body
            .get("alasan")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if !(user.role == "ADMIN" && !reason.is_empty()) {
            return Err(ApiError::conflict("Permohonan terkunci pada status ini."));
        }
    }

    let mut p = old.clone();
    apply_body(&body, &mut p, true)?;
    if body.contains_key("id_debitur") {
        ensure_debtor(&st, &p.cif).await?;
    }
    recompute(&mut p);
    validate(&p, false)?;

    let ip = audit::client_ip(&headers);
    let changes = diff(&old, &p);
    let mut tx = st.pool.begin().await?;
    write_update(&mut tx, &p).await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "PERMOHONAN_KREDIT",
        Some(&p.id_kredit),
        Some(changes),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(load(&st, &id).await?))
}
