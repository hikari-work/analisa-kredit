//! AGN-9: patch an agunan-kredit relasi.

use super::*;

pub(super) async fn patch_relation(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path((credit_id, collateral_id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> ApiResult<Json<Value>> {
    user.require_role(&["AO"])?;
    let map = body
        .as_object()
        .ok_or_else(|| field_err("body", "harus objek"))?;

    let current = sqlx::query_as::<
        _,
        (
            Decimal,
            String,
            Option<i16>,
            Option<Decimal>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT nilai_diagunkan, pengikatan, peringkat, nilai_pengikatan, notaris, id_penjamin
           FROM agunan_kredit WHERE id_agunan = $1 AND id_kredit = $2",
    )
    .bind(&collateral_id)
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Relasi agunan tidak ditemukan."))?;

    let mut input = RelationInput {
        nilai_diagunkan: Some(current.0),
        pengikatan: Some(current.1),
        peringkat: current.2,
        nilai_pengikatan: current.3,
        notaris: current.4,
        id_penjamin: current.5,
    };

    if let Some(v) = map.get("nilai_diagunkan") {
        input.nilai_diagunkan = if v.is_null() {
            None
        } else {
            Some(dec_value(v).ok_or_else(|| field_err("nilai_diagunkan", "harus angka"))?)
        };
    }
    if let Some(v) = map.get("pengikatan") {
        input.pengikatan = if v.is_null() {
            None
        } else {
            Some(
                v.as_str()
                    .ok_or_else(|| field_err("pengikatan", "harus teks"))?
                    .to_string(),
            )
        };
    }
    if let Some(v) = map.get("peringkat") {
        input.peringkat = if v.is_null() {
            None
        } else {
            Some(
                v.as_i64()
                    .map(|n| n as i16)
                    .ok_or_else(|| field_err("peringkat", "harus angka"))?,
            )
        };
    }
    if let Some(v) = map.get("nilai_pengikatan") {
        input.nilai_pengikatan = if v.is_null() {
            None
        } else {
            Some(dec_value(v).ok_or_else(|| field_err("nilai_pengikatan", "harus angka"))?)
        };
    }
    if let Some(v) = map.get("notaris") {
        input.notaris = if v.is_null() {
            None
        } else {
            Some(
                v.as_str()
                    .ok_or_else(|| field_err("notaris", "harus teks"))?
                    .to_string(),
            )
        };
    }
    if let Some(v) = map.get("id_penjamin") {
        input.id_penjamin = if v.is_null() {
            None
        } else {
            Some(
                v.as_str()
                    .ok_or_else(|| field_err("id_penjamin", "harus teks"))?
                    .to_string(),
            )
        };
    }

    validate_relation(&input)?;

    let ip = crate::shared::audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    ensure_guarantor(&mut tx, &input).await?;
    sqlx::query(
        "UPDATE agunan_kredit
            SET nilai_diagunkan = $3, pengikatan = $4, peringkat = $5,
                nilai_pengikatan = $6, notaris = $7, id_penjamin = $8
          WHERE id_agunan = $1 AND id_kredit = $2",
    )
    .bind(&collateral_id)
    .bind(&credit_id)
    .bind(input.nilai_diagunkan)
    .bind(input.pengikatan.as_deref())
    .bind(input.peringkat)
    .bind(input.nilai_pengikatan)
    .bind(non_empty(&input.notaris))
    .bind(non_empty(&input.id_penjamin))
    .execute(&mut *tx)
    .await?;
    crate::shared::audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "agunan_kredit",
        Some(&collateral_id),
        Some(json!({ "id_kredit": credit_id, "relasi": relation_payload(&input) })),
        ip.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "id_agunan": collateral_id,
        "id_kredit": credit_id,
        "relasi": relation_payload(&input),
    })))
}
