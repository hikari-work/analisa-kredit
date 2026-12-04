//! PRM-2.

use super::*;

pub(super) async fn create(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<(StatusCode, Json<CreditApplication>)> {
    user.require_role(&["AO", "KEPALA_CABANG"])?;

    let office_code = match body.get("kode_kantor") {
        Some(v) => {
            let s = req_text(v, "kode_kantor")?;
            if user.role != "ADMIN" && s != user.kode_kantor {
                return Err(ApiError::forbidden("Di luar scope kantor."));
            }
            s
        }
        None => {
            if user.role == "ADMIN" {
                return Err(bad("kode_kantor", "wajib diisi untuk ADMIN"));
            }
            user.kode_kantor.clone()
        }
    };
    let office_exists: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM ref_kantor WHERE kode=$1")
        .bind(&office_code)
        .fetch_optional(&st.pool)
        .await?;
    if office_exists.is_none() {
        return Err(ApiError::not_found("Kantor tidak ditemukan."));
    }

    let mut p = blank();
    p.kode_kantor = office_code.clone();
    apply_body(&body, &mut p, false)?;
    ensure_debtor(&st, &p.cif).await?;
    recompute(&mut p);
    validate(&p, true)?;

    let ip = audit::client_ip(&headers);
    for attempt in 0..5 {
        let at = jakarta_now() + Duration::seconds(attempt);
        p.id_kredit = new_id(&office_code, &at);
        p.tanggal_ajuan = at.date_naive();
        p.status = "DRAFT".into();

        let mut tx = st.pool.begin().await?;
        match insert(&mut tx, &p, user.id).await {
            Ok(()) => {
                audit::log(
                    &mut *tx,
                    Some(user.id),
                    &user.username,
                    "CREATE",
                    "PERMOHONAN_KREDIT",
                    Some(&p.id_kredit),
                    Some(json!({"id_kredit": p.id_kredit, "cif": p.cif})),
                    ip.as_deref(),
                )
                .await?;
                tx.commit().await?;
                return Ok((StatusCode::CREATED, Json(p)));
            }
            Err(e) if is_unique(&e) => {
                let _ = tx.rollback().await;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Err(ApiError::conflict(
        "Gagal membuat nomor aplikasi, coba lagi.",
    ))
}
