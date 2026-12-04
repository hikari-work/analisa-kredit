//! AKU-10..12: laba rugi item create, patch, and delete.

use super::*;

pub(super) fn kind_item(input: &str) -> ApiResult<String> {
    let s = input.trim().to_uppercase();
    if matches!(s.as_str(), "PENDAPATAN" | "BIAYA") {
        Ok(s)
    } else {
        Err(ApiError::validation("jenis tidak valid.")
            .field("jenis", "harus PENDAPATAN atau BIAYA"))
    }
}

pub(super) fn group_item(input: &str) -> ApiResult<String> {
    let s = input.trim().to_uppercase();
    if matches!(s.as_str(), "USAHA" | "LAINNYA" | "RUMAH_TANGGA") {
        Ok(s)
    } else {
        Err(ApiError::validation("kelompok tidak valid.")
            .field("kelompok", "harus USAHA, LAINNYA, atau RUMAH_TANGGA"))
    }
}

pub(super) fn combo_ok(kind: &str, group: &str) -> bool {
    matches!(
        (kind, group),
        ("PENDAPATAN", "USAHA")
            | ("PENDAPATAN", "LAINNYA")
            | ("BIAYA", "USAHA")
            | ("BIAYA", "RUMAH_TANGGA")
    )
}

pub(super) fn check_combo(kind: &str, group: &str) -> ApiResult<()> {
    if combo_ok(kind, group) {
        Ok(())
    } else {
        Err(
            ApiError::unprocessable("Kombinasi jenis dan kelompok tidak valid.")
                .field("kelompok", "tidak cocok dengan jenis"),
        )
    }
}

#[derive(Deserialize)]
pub(super) struct ItemBody {
    pub(super) jenis: Option<String>,
    pub(super) kelompok: Option<String>,
    pub(super) coa1: Option<String>,
    pub(super) keterangan: Option<String>,
    pub(super) nominal: Option<Decimal>,
}

pub(super) async fn create_item(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<ItemBody>,
) -> ApiResult<(StatusCode, Json<ItemRow>)> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    let kind = kind_item(&required_text(body.jenis, "jenis")?)?;
    let group = group_item(&required_text(body.kelompok, "kelompok")?)?;
    check_combo(&kind, &group)?;
    let coa1 = required_text(body.coa1, "coa1")?;
    let description = required_text(body.keterangan, "keterangan")?;
    let amount = required_money(body.nominal, "nominal")?;
    reject_negative(amount, "nominal")?;

    let mut tx = st.pool.begin().await?;
    let status = lock_header(&mut tx, id).await?;
    ensure_draft(&status)?;

    let item = sqlx::query_as::<_, ItemRow>(
        "INSERT INTO laba_rugi_item (analisa_id, jenis, kelompok, coa1, keterangan, nominal, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7)
         RETURNING id, jenis, kelompok, coa1, keterangan, nominal",
    )
    .bind(id)
    .bind(&kind)
    .bind(&group)
    .bind(&coa1)
    .bind(&description)
    .bind(amount)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "CREATE",
        "laba_rugi_item",
        Some(&item.id.to_string()),
        Some(
            json!({"after": {"analisa_id": id, "jenis": kind, "kelompok": group,
                              "coa1": coa1, "keterangan": description, "nominal": amount}}),
        ),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(item)))
}

#[derive(Deserialize)]
pub(super) struct ItemPatch {
    pub(super) jenis: Option<String>,
    pub(super) kelompok: Option<String>,
    pub(super) coa1: Option<String>,
    pub(super) keterangan: Option<String>,
    pub(super) nominal: Option<Decimal>,
}

#[derive(sqlx::FromRow)]
pub(super) struct ItemDb {
    pub(super) jenis: String,
    pub(super) kelompok: String,
    pub(super) coa1: String,
    pub(super) keterangan: String,
    pub(super) nominal: Decimal,
}

pub(super) async fn patch_item(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path((id, item_id)): Path<(i64, i64)>,
    Json(body): Json<ItemPatch>,
) -> ApiResult<Json<ItemRow>> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    let mut tx = st.pool.begin().await?;
    let status = lock_header(&mut tx, id).await?;
    ensure_draft(&status)?;
    let cur: Option<ItemDb> = sqlx::query_as(
        "SELECT jenis, kelompok, coa1, keterangan, nominal
           FROM laba_rugi_item WHERE id=$1 AND analisa_id=$2",
    )
    .bind(item_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(cur) = cur else {
        return Err(ApiError::not_found("Item laba rugi tidak ditemukan."));
    };

    let kind = match body.jenis {
        Some(s) => kind_item(&s)?,
        None => cur.jenis.clone(),
    };
    let group = match body.kelompok {
        Some(s) => group_item(&s)?,
        None => cur.kelompok.clone(),
    };
    check_combo(&kind, &group)?;
    let coa1 = match body.coa1 {
        Some(s) => required_text(Some(s), "coa1")?,
        None => cur.coa1.clone(),
    };
    let description = match body.keterangan {
        Some(s) => required_text(Some(s), "keterangan")?,
        None => cur.keterangan.clone(),
    };
    let amount = body.nominal.unwrap_or(cur.nominal);
    reject_negative(amount, "nominal")?;

    let item = sqlx::query_as::<_, ItemRow>(
        "UPDATE laba_rugi_item
            SET jenis=$3, kelompok=$4, coa1=$5, keterangan=$6, nominal=$7, updated_at=now()
          WHERE id=$1 AND analisa_id=$2
          RETURNING id, jenis, kelompok, coa1, keterangan, nominal",
    )
    .bind(item_id)
    .bind(id)
    .bind(&kind)
    .bind(&group)
    .bind(&coa1)
    .bind(&description)
    .bind(amount)
    .fetch_one(&mut *tx)
    .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "laba_rugi_item",
        Some(&item_id.to_string()),
        Some(json!({
            "before": {"jenis": cur.jenis, "kelompok": cur.kelompok, "coa1": cur.coa1,
                       "keterangan": cur.keterangan, "nominal": cur.nominal},
            "after": {"jenis": kind, "kelompok": group, "coa1": coa1,
                      "keterangan": description, "nominal": amount}
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(Json(item))
}

pub(super) async fn delete_item(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path((id, item_id)): Path<(i64, i64)>,
) -> ApiResult<StatusCode> {
    user.require_role(&["ADMIN", "ANALIS"])?;

    let mut tx = st.pool.begin().await?;
    let status = lock_header(&mut tx, id).await?;
    ensure_draft(&status)?;

    let done = sqlx::query("DELETE FROM laba_rugi_item WHERE id=$1 AND analisa_id=$2")
        .bind(item_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::not_found("Item laba rugi tidak ditemukan."));
    }
    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "DELETE",
        "laba_rugi_item",
        Some(&item_id.to_string()),
        None,
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
