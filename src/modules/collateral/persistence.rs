//! Detail payload construction and agunan/relasi persistence.

use super::*;

pub(super) fn or_default(m: &mut Map<String, Value>, key: &str, v: Value) {
    if m.get(key).is_none_or(Value::is_null) {
        m.insert(key.to_string(), v);
    }
}

pub(super) fn detail_payload(
    id: &str,
    shape: &str,
    detail: &Map<String, Value>,
) -> Map<String, Value> {
    let mut m = detail.clone();
    m.insert("id_agunan".to_string(), json!(id));
    if shape == "TANAH_BANGUNAN" {
        or_default(&mut m, "nib", json!(false));
        or_default(&mut m, "luas_tanah_toleransi", json!(false));
        or_default(&mut m, "luas_bangunan_toleransi", json!(false));
        or_default(&mut m, "fasilitas", json!([]));
        or_default(&mut m, "nilai_pasar_tanah", json!(0));
        or_default(&mut m, "nilai_bank_tanah", json!(0));
        or_default(&mut m, "ada_bangunan", json!(false));
    }
    m
}

pub(super) async fn insert_detail(
    tx: &mut Transaction<'_, Postgres>,
    shape: &str,
    id: &str,
    detail: &Map<String, Value>,
) -> ApiResult<()> {
    let table = child_table(shape);
    let payload = Value::Object(detail_payload(id, shape, detail));
    let sql = format!(
        "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table}, $1::jsonb)"
    );
    sqlx::query(&sql).bind(payload).execute(&mut **tx).await?;
    Ok(())
}

pub(super) fn relation_payload(r: &RelationInput) -> Value {
    json!({
        "nilai_diagunkan": r.nilai_diagunkan.map(f64v),
        "pengikatan": r.pengikatan,
        "peringkat": r.peringkat,
        "nilai_pengikatan": r.nilai_pengikatan.map(f64v),
        "notaris": r.notaris,
        "id_penjamin": r.id_penjamin,
    })
}

pub(super) fn parse_relation(v: Value) -> ApiResult<RelationInput> {
    if v.is_null() {
        return Ok(RelationInput::default());
    }
    serde_json::from_value(v).map_err(|e| {
        ApiError::validation("Body relasi tidak valid.").field("relasi", e.to_string())
    })
}

pub(super) async fn ensure_guarantor(
    tx: &mut Transaction<'_, Postgres>,
    r: &RelationInput,
) -> ApiResult<()> {
    if let Some(id) = non_empty(&r.id_penjamin) {
        let found: Option<i32> = sqlx::query_scalar("SELECT 1 FROM debitur WHERE cif = $1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?;
        if found.is_none() {
            return Err(ApiError::not_found("Penjamin tidak ditemukan."));
        }
    }
    Ok(())
}

pub(super) async fn insert_relation(
    tx: &mut Transaction<'_, Postgres>,
    collateral_id: &str,
    credit_id: &str,
    r: &RelationInput,
    by: Uuid,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO agunan_kredit
             (id_agunan, id_kredit, nilai_diagunkan, pengikatan, peringkat,
              nilai_pengikatan, notaris, id_penjamin, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(collateral_id)
    .bind(credit_id)
    .bind(r.nilai_diagunkan)
    .bind(r.pengikatan.as_deref())
    .bind(r.peringkat)
    .bind(r.nilai_pengikatan)
    .bind(non_empty(&r.notaris))
    .bind(non_empty(&r.id_penjamin))
    .bind(by)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
