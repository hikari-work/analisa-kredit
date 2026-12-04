//! LCM-4 putusan.

use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DecisionBody {
    pub(super) keputusan: i16,
    pub(super) catatan: String,
    pub(super) syarat_covenant: Option<String>,
}

pub(super) async fn create_decision(
    State(st): State<AppState>,
    user: AuthUser,
    Path(credit_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let body: DecisionBody = parse_body(body)?;

    if !matches!(body.keputusan, 3 | 4) {
        return Err(
            ApiError::validation("keputusan harus 3 atau 4.").field("keputusan", "harus 3 atau 4")
        );
    }
    let note = body.catatan.trim().to_string();
    let note_len = note.chars().count();
    if note_len == 0 || note_len > 10_000 {
        return Err(ApiError::validation("catatan wajib 1..10000 karakter.")
            .field("catatan", "wajib 1..10000 karakter"));
    }
    let covenant = body
        .syarat_covenant
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(s) = &covenant
        && s.chars().count() > 10_000
    {
        return Err(
            ApiError::validation("syarat_covenant maksimal 10000 karakter.")
                .field("syarat_covenant", "maksimal 10000 karakter"),
        );
    }
    let covenant = if body.keputusan == 3 { covenant } else { None };

    let mut tx = st.pool.begin().await?;
    let head: Option<(i16, String, String)> = sqlx::query_as(
        "SELECT kp.kewenangan, kp.status, pk.kode_kantor
           FROM komite_putusan kp
           JOIN permohonan_kredit pk USING (id_kredit)
          WHERE kp.id_kredit = $1
          FOR UPDATE OF kp",
    )
    .bind(&credit_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((authority, status, office_code)) = head else {
        return Err(ApiError::not_found("Kredit komite tidak ditemukan."));
    };
    if !can_see(&user, &office_code) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }
    if !can_decide(&user.role, authority) {
        return Err(ApiError::forbidden(
            "Role Anda bukan pemutus kewenangan ini.",
        ));
    }
    if !matches!(status.as_str(), "SUBMITTED" | "IN_REVIEW") {
        return Err(ApiError::conflict("Keputusan akhir sudah ada."));
    }

    let (d1, d2, d9): (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE divisi = 1),
                count(*) FILTER (WHERE divisi = 2),
                count(*) FILTER (WHERE divisi = 9)
           FROM komite_disposisi
          WHERE id_kredit = $1",
    )
    .bind(&credit_id)
    .fetch_one(&mut *tx)
    .await?;
    if d9 > 0 {
        return Err(ApiError::conflict("Keputusan akhir sudah ada."));
    }
    if d1 < 1 || d2 < 1 {
        return Err(ApiError::conflict(
            "Minimal satu disposisi divisi Bisnis dan satu divisi Analis diperlukan.",
        ));
    }

    let new_status = match (body.keputusan, covenant.is_some()) {
        (4, _) => "REJECTED",
        (3, true) => "COVENANT",
        _ => "DECIDED",
    };

    let (name, db_role): (String, String) =
        sqlx::query_as("SELECT nama, role FROM pengguna WHERE id = $1")
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
    let position = position_of(&db_role);

    let (id, created_at): (i64, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO komite_disposisi
             (id_kredit, divisi, keputusan, catatan, syarat_covenant,
              pemutus_id, pemutus_nama, pemutus_jabatan)
         VALUES ($1, 9, $2, $3, $4, $5, $6, $7)
         RETURNING id, created_at",
    )
    .bind(&credit_id)
    .bind(body.keputusan)
    .bind(&note)
    .bind(covenant.as_deref())
    .bind(user.id)
    .bind(&name)
    .bind(position)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("UPDATE komite_putusan SET status = $2, decided_at = now() WHERE id_kredit = $1")
        .bind(&credit_id)
        .bind(new_status)
        .execute(&mut *tx)
        .await?;

    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "komite_disposisi",
        Some(&id.to_string()),
        Some(json!({"divisi": 9, "keputusan": body.keputusan, "catatan": &note})),
        ip.as_deref(),
    )
    .await?;
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "komite_putusan",
        Some(&credit_id),
        Some(json!({"before": {"status": status}, "after": {"status": new_status}})),
        ip.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "divisi": 9,
            "keputusan": body.keputusan,
            "keputusan_label": decision_label(body.keputusan),
            "catatan": note,
            "syarat_covenant": covenant,
            "pemutus_nama": name,
            "pemutus_jabatan": position,
            "created_at": created_at,
            "status": new_status,
        })),
    ))
}
