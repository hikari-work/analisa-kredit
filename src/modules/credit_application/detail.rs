//! PRM-3: detail.

use super::*;

pub(super) async fn detail(
    State(st): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let p = load(&st, &id).await?;
    ensure_scope(&user, &p.kode_kantor)?;
    let dev = deviation_rows(&st, &id).await?;
    let mut v = serde_json::to_value(&p).map_err(|_| ApiError::internal("Kesalahan server."))?;
    if let Value::Object(o) = &mut v {
        o.insert(
            "deviasi".into(),
            serde_json::to_value(dev).unwrap_or_else(|_| Value::Array(Vec::new())),
        );
    }
    Ok(Json(v))
}
