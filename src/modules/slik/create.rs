//! SLK-3: create.

use super::*;

pub(super) async fn create(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ApiResult<(StatusCode, Json<SlikItem>)> {
    user.require_role(&["AO", "ANALIS"])?;
    let (credit_id, input) = create_body(&body)?;
    validate(&input, true)?;
    let (cif, office_code) = credit_ctx(&st.pool, &credit_id).await?;
    if !user.can_see_office(&office_code) {
        return Err(ApiError::forbidden("Kredit di luar kantor Anda."));
    }
    if !ljk_exists(&st.pool, &input.kode_ljk).await? {
        return Err(
            ApiError::not_found("LJK tidak ditemukan.").field("kode_ljk", "tidak ditemukan")
        );
    }

    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    let (id,): (i64,) = sqlx::query_as::<_, (i64,)>(
        "INSERT INTO slik
             (cif, id_kredit, status_milik, nama_pemilik, kode_ljk, nomor_pinjaman,
              sistem_angsuran, jangka_waktu, kualitas, jenis_penggunaan, plafon,
              bakidebet, tunggakan_bunga, tunggakan_pokok, total_angsuran,
              status_permohonan, digabung, keterangan)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)
         RETURNING id",
    )
    .bind(&cif)
    .bind(&credit_id)
    .bind(input.status_milik)
    .bind(&input.nama_pemilik)
    .bind(&input.kode_ljk)
    .bind(input.nomor_pinjaman.as_deref())
    .bind(input.sistem_angsuran)
    .bind(input.jangka_waktu)
    .bind(input.kualitas)
    .bind(input.jenis_penggunaan)
    .bind(input.plafon)
    .bind(input.bakidebet)
    .bind(input.tunggakan_bunga)
    .bind(input.tunggakan_pokok)
    .bind(input.total_angsuran)
    .bind(input.status_permohonan)
    .bind(input.digabung)
    .bind(input.keterangan.as_deref())
    .fetch_one(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "slik",
        Some(&id.to_string()),
        Some(audit_payload(&input)),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(fetch_item(&st.pool, id).await?)))
}
