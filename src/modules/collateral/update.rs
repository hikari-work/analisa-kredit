//! AGN-6: update an agunan.

use super::*;

pub(super) async fn update_collateral(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult<Json<Value>> {
    user.require_role(&["AO"])?;
    let map = body
        .as_object()
        .ok_or_else(|| field_err("body", "harus objek"))?;

    let (kind_code, group) = sqlx::query_as::<_, (String, String)>(
        "SELECT a.kode_jenis, j.kelompok
           FROM agunan a
           JOIN ref_jenis_agunan j ON j.kode = a.kode_jenis
          WHERE a.id_agunan = $1 AND a.deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Agunan tidak ditemukan."))?;

    if let Some(v) = map.get("kode_jenis")
        && v.as_str() != Some(kind_code.as_str())
    {
        return Err(field_err("kode_jenis", "tidak boleh berubah"));
    }

    let mut detail = map.clone();
    detail.remove("kode_jenis");
    detail.remove("relasi");
    detail.remove("id_kredit");
    if let Some(Value::Object(nested)) = detail.remove("detail") {
        for (k, v) in nested {
            detail.insert(k, v);
        }
    }
    let shape = shape_of(&group, &kind_code);
    validate_detail(shape, &detail)?;
    let (market, bank, appr_p, appr_l) = parent_values(shape, &detail)?;

    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    sqlx::query(
        "UPDATE agunan
            SET nilai_pasar = $2, nilai_bank = $3,
                nilai_appraisal_pasar = $4, nilai_appraisal_likuidasi = $5
          WHERE id_agunan = $1 AND deleted_at IS NULL",
    )
    .bind(&id)
    .bind(market)
    .bind(bank)
    .bind(appr_p)
    .bind(appr_l)
    .execute(&mut *tx)
    .await?;

    let table = child_table(shape);
    let sql = format!("DELETE FROM {table} WHERE id_agunan = $1");
    sqlx::query(&sql).bind(&id).execute(&mut *tx).await?;
    insert_detail(&mut tx, shape, &id, &detail).await?;
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "agunan",
        Some(&id),
        Some(json!({ "kode_jenis": kind_code, "detail": Value::Object(detail.clone()) })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let detail_out = Value::Object(detail_payload(&id, shape, &detail));
    Ok(Json(json!({
        "id_agunan": id,
        "kode_jenis": kind_code,
        "bentuk": shape,
        "nilai_pasar": f64v(market),
        "nilai_bank": f64v(bank),
        "nilai_appraisal_pasar": f64v(appr_p),
        "nilai_appraisal_likuidasi": f64v(appr_l),
        "detail": detail_out,
    })))
}
