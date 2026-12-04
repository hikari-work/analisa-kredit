//! LCM-3 disposisi.

use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DispositionBody {
    pub(super) divisi: i16,
    pub(super) keputusan: i16,
    pub(super) catatan: String,
    pub(super) syarat_covenant: Option<String>,
}

pub(super) async fn create_disposition(
    State(st): State<AppState>,
    user: AuthUser,
    Path(credit_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let body: DispositionBody = parse_body(body)?;

    if !(1..=4).contains(&body.divisi) {
        return Err(
            ApiError::validation("divisi harus 1, 2, 3, atau 4.").field("divisi", "harus 1..4")
        );
    }
    if !matches!(body.keputusan, 1 | 2) {
        return Err(
            ApiError::validation("keputusan harus 1 atau 2.").field("keputusan", "harus 1 atau 2")
        );
    }
    if body.syarat_covenant.is_some() {
        return Err(
            ApiError::validation("syarat_covenant harus null untuk divisi 1..4.")
                .field("syarat_covenant", "harus null"),
        );
    }
    let note = body.catatan.trim().to_string();
    let note_len = note.chars().count();
    if note_len == 0 || note_len > 10_000 {
        return Err(ApiError::validation("catatan wajib 1..10000 karakter.")
            .field("catatan", "wajib 1..10000 karakter"));
    }
    if !role_can_write_division(&user.role, body.divisi) {
        return Err(ApiError::forbidden(
            "Role Anda tidak boleh menulis divisi ini.",
        ));
    }

    let mut tx = st.pool.begin().await?;
    let head: Option<(String, String)> = sqlx::query_as(
        "SELECT kp.status, pk.kode_kantor
           FROM komite_putusan kp
           JOIN permohonan_kredit pk USING (id_kredit)
          WHERE kp.id_kredit = $1
          FOR UPDATE OF kp",
    )
    .bind(&credit_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, office_code)) = head else {
        return Err(ApiError::not_found("Kredit komite tidak ditemukan."));
    };
    if !can_see(&user, &office_code) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }
    if !matches!(status.as_str(), "SUBMITTED" | "IN_REVIEW") {
        return Err(ApiError::conflict(
            "Status komite tidak mengizinkan disposisi.",
        ));
    }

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
         VALUES ($1,$2,$3,$4,NULL,$5,$6,$7)
         RETURNING id, created_at",
    )
    .bind(&credit_id)
    .bind(body.divisi)
    .bind(body.keputusan)
    .bind(&note)
    .bind(user.id)
    .bind(&name)
    .bind(position)
    .fetch_one(&mut *tx)
    .await?;

    let ip = audit::client_ip(&headers);
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "komite_disposisi",
        Some(&id.to_string()),
        Some(json!({"divisi": body.divisi, "keputusan": body.keputusan, "catatan": &note})),
        ip.as_deref(),
    )
    .await?;

    if status != "IN_REVIEW" {
        sqlx::query("UPDATE komite_putusan SET status = 'IN_REVIEW' WHERE id_kredit = $1")
            .bind(&credit_id)
            .execute(&mut *tx)
            .await?;
        audit::log(
            &mut *tx,
            Some(user.id),
            &user.username,
            "UPDATE",
            "komite_putusan",
            Some(&credit_id),
            Some(json!({"before": {"status": status}, "after": {"status": "IN_REVIEW"}})),
            ip.as_deref(),
        )
        .await?;
    }

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "divisi": body.divisi,
            "keputusan": body.keputusan,
            "keputusan_label": decision_label(body.keputusan),
            "catatan": note,
            "syarat_covenant": Value::Null,
            "pemutus_nama": name,
            "pemutus_jabatan": position,
            "created_at": created_at,
        })),
    ))
}
