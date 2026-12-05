//! SIM-1..SIM-4 handlers.

use super::*;

pub(super) async fn compute_only(
    _user: AuthUser,
    Json(body): Json<Value>,
) -> ApiResult<Json<Schedule>> {
    let input = parse_input(raw_from_body(body))?;
    Ok(Json(compute_schedule(&input)))
}

pub(super) async fn save(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<SaveResponse>)> {
    user.require_role(&["AO", "ANALIS"])?;

    let input = parse_input(raw_from_body(body))?;
    let schedule = compute_schedule(&input);
    let snapshot = serde_json::to_value(&schedule.hasil)
        .map_err(|e| ApiError::internal(format!("Gagal menyimpan hasil: {e}")))?;

    let mut tx = st.pool.begin().await?;
    let (id, created_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO simulasi
             (jumlah_kredit, jangka_waktu, suku_bunga, sistem_angsuran,
              tanggal_realisasi, dibuat_oleh, hasil)
         VALUES ($1,$2,$3,$4,$5,$6,$7)
         RETURNING id, created_at",
    )
    .bind(schedule.jumlah_kredit)
    .bind(input.jangka as i16)
    .bind(input.suku)
    .bind(&input.sistem)
    .bind(input.tanggal)
    .bind(user.id)
    .bind(snapshot)
    .fetch_one(&mut *tx)
    .await?;

    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "simulasi",
        Some(&id.to_string()),
        Some(json!({
            "jumlah_kredit": f64v(schedule.jumlah_kredit),
            "jangka_waktu": input.jangka,
            "suku_bunga": f64v(input.suku),
            "sistem_angsuran": input.sistem,
            "tanggal_realisasi": input.tanggal.to_string(),
            "total_bunga": f64v(schedule.total_bunga),
            "total_pembayaran": f64v(schedule.total_pembayaran),
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(SaveResponse {
            id,
            created_at,
            jadwal: schedule,
        }),
    ))
}

type SimulationResultRow = (
    Decimal,
    i16,
    Decimal,
    String,
    NaiveDate,
    Uuid,
    Option<Value>,
    DateTime<Utc>,
);

pub(super) async fn result(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let id = Uuid::parse_str(&id).map_err(|_| ApiError::not_found("Simulasi tidak ditemukan."))?;

    let row: Option<SimulationResultRow> = sqlx::query_as(
        "SELECT jumlah_kredit, jangka_waktu, suku_bunga, sistem_angsuran,
                tanggal_realisasi, dibuat_oleh, hasil, created_at
           FROM simulasi
          WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&st.pool)
    .await?;

    let Some((amount, term, rate, system, date, created_by, snapshot, created_at)) = row else {
        return Err(ApiError::not_found("Simulasi tidak ditemukan."));
    };
    if user.id != created_by && !matches!(user.role.as_str(), "ADMIN" | "AUDITOR") {
        return Err(ApiError::forbidden(
            "Anda tidak berhak membaca simulasi ini.",
        ));
    }

    let input = Input {
        jumlah: amount,
        jangka: term as i32,
        suku: rate,
        sistem: system,
        tanggal: date,
    };
    let schedule = compute_schedule(&input);
    let mut out = serde_json::to_value(SaveResponse {
        id,
        created_at,
        jadwal: schedule,
    })
    .map_err(|e| ApiError::internal(format!("Gagal menyusun respons: {e}")))?;
    if let Some(snap) = snapshot
        && snap.is_array()
        && let Value::Object(m) = &mut out
    {
        m.insert("hasil".to_string(), snap);
    }
    Ok(Json(out))
}

pub(super) async fn pdf(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Query(q): Query<RawQuery>,
) -> ApiResult<Response> {
    let input = parse_input(q)?;
    let schedule = compute_schedule(&input);

    let mut tx = st.pool.begin().await?;
    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "PRINT",
        "simulasi",
        None,
        Some(json!({
            "jumlah_kredit": f64v(schedule.jumlah_kredit),
            "jangka_waktu": input.jangka,
            "suku_bunga": f64v(input.suku),
            "sistem_angsuran": input.sistem,
            "tanggal_realisasi": input.tanggal.to_string(),
        })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let mut doc = Doc::new("SIMULASI ANGSURAN");
    doc.kv("Jumlah Kredit", format_money(schedule.jumlah_kredit));
    doc.kv("Jangka Waktu", input.jangka);
    doc.kv("Suku Bunga", format_rate(input.suku));
    doc.kv("Sistem Angsuran", &input.sistem);
    doc.kv("Tanggal Realisasi", input.tanggal);
    doc.blank();
    doc.line("No Tanggal Pokok Bunga Total Saldo");
    for r in &schedule.hasil {
        doc.line(format!(
            "{} {} {} {} {} {}",
            r.no,
            r.tanggal,
            format_money(r.pokok),
            format_money(r.bunga),
            format_money(r.total),
            format_money(r.saldo)
        ));
    }

    let ts = Utc::now().format("%Y%m%d%H%M%S");
    let cdisp = HeaderValue::from_str(&format!("inline; filename=\"simulasi-{ts}.pdf\""))
        .map_err(|_| ApiError::internal("Nama berkas tidak valid."))?;
    let mut resp = Response::new(axum::body::Body::from(doc.into_pdf()));
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    h.insert(header::CONTENT_DISPOSITION, cdisp);
    Ok(resp)
}
