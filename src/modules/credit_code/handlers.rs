//! SDK-1..SDK-4 handlers and ref lookups.

use super::*;

pub(super) async fn get_credit_code(
    State(st): State<AppState>,
    _user: AuthUser,
    Path(credit_id): Path<String>,
) -> ApiResult<Json<CreditCodeResponse>> {
    ensure_credit(&st, &credit_id).await?;
    let row = load_credit_code(&st.pool, &credit_id).await?;
    Ok(Json(CreditCodeResponse::new(&credit_id, row)))
}

pub(super) async fn put_credit_code(
    State(st): State<AppState>,
    user: AuthUser,
    Path(credit_id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Map<String, Value>>,
) -> ApiResult<Json<CreditCodeResponse>> {
    user.require_role_exact(&WRITE_ROLES)?;
    ensure_credit(&st, &credit_id).await?;

    let (input, mut errors) = parse_body(body);
    errors.extend(validate(&input));
    errors.extend(check_refs(&st, &input).await?);
    if !errors.is_empty() {
        let mut err = ApiError::validation("Data sandi kredit tidak valid.");
        for (field, msg) in errors {
            err = err.field(field, msg);
        }
        return Err(err);
    }

    let mut tx = st.pool.begin().await?;
    let before = load_credit_code(&mut *tx, &credit_id).await?;
    sqlx::query(UPSERT)
        .bind(&credit_id)
        .bind(&input.kategori_debitur)
        .bind(&input.jenis_kredit)
        .bind(&input.sifat_kredit)
        .bind(&input.jenis_penggunaan)
        .bind(&input.orientasi_penggunaan)
        .bind(&input.sektor_ekonomi)
        .bind(&input.lokasi_proyek)
        .bind(input.nilai_proyek.unwrap_or_default())
        .bind(&input.jenis_suku_bunga)
        .bind(&input.jenis_laporan_agunan)
        .bind(&input.skim_akad_kredit)
        .bind(&input.kredit_program)
        .bind(&input.golongan_penjamin)
        .bind(&input.bmpk)
        .bind(&input.golongan_nasabah)
        .bind(&input.cara_restruk)
        .bind(input.frekuensi_restruk)
        .bind(input.awal_restruk)
        .bind(input.akhir_restruk)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;

    audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPDATE",
        "sandi_kredit",
        Some(&credit_id),
        Some(json!({
            "before": serde_json::to_value(&before).unwrap_or(Value::Null),
            "after": serde_json::to_value(&input).unwrap_or(Value::Null),
        })),
        audit::client_ip(&headers).as_deref(),
    )
    .await?;
    tx.commit().await?;

    let after = load_credit_code(&st.pool, &credit_id).await?;
    Ok(Json(CreditCodeResponse::new(&credit_id, after)))
}

#[derive(Serialize)]
pub(super) struct CreditCodeRefs {
    pub(super) kategori_debitur: Vec<RefRow>,
    pub(super) jenis_kredit: Vec<RefRow>,
    pub(super) sifat_kredit: Vec<RefRow>,
    pub(super) jenis_penggunaan: Vec<RefRow>,
    pub(super) orientasi_penggunaan: Vec<RefRow>,
    pub(super) jenis_suku_bunga: Vec<RefRow>,
    pub(super) jenis_laporan_agunan: Vec<RefRow>,
    pub(super) skim_akad_kredit: Vec<RefRow>,
    pub(super) kredit_program: Vec<RefRow>,
    pub(super) golongan_penjamin: Vec<RefRow>,
    pub(super) bmpk: Vec<RefRow>,
    pub(super) golongan_nasabah: Vec<RefRow>,
    pub(super) cara_restruk: Vec<RefRow>,
}

pub(super) async fn ref_list(st: &AppState, table: &str) -> ApiResult<Vec<RefRow>> {
    Ok(
        sqlx::query_as::<_, RefRow>(&format!("SELECT kode, nama FROM {table} ORDER BY kode"))
            .fetch_all(&st.pool)
            .await?,
    )
}

pub(super) async fn credit_code_refs(
    State(st): State<AppState>,
    _user: AuthUser,
) -> ApiResult<Json<CreditCodeRefs>> {
    Ok(Json(CreditCodeRefs {
        kategori_debitur: ref_list(&st, "ref_kategori_debitur").await?,
        jenis_kredit: ref_list(&st, "ref_jenis_kredit").await?,
        sifat_kredit: ref_list(&st, "ref_sifat_kredit").await?,
        jenis_penggunaan: ref_list(&st, "ref_jenis_penggunaan").await?,
        orientasi_penggunaan: ref_list(&st, "ref_orientasi_penggunaan").await?,
        jenis_suku_bunga: ref_list(&st, "ref_jenis_suku_bunga").await?,
        jenis_laporan_agunan: ref_list(&st, "ref_jenis_laporan_agunan").await?,
        skim_akad_kredit: ref_list(&st, "ref_skim_akad").await?,
        kredit_program: ref_list(&st, "ref_kredit_program").await?,
        golongan_penjamin: ref_list(&st, "ref_golongan_penjamin").await?,
        bmpk: ref_list(&st, "ref_bmpk").await?,
        golongan_nasabah: ref_list(&st, "ref_golongan_nasabah").await?,
        cara_restruk: ref_list(&st, "ref_cara_restruk").await?,
    }))
}

#[derive(Deserialize)]
pub(super) struct ProjectLocationQuery {
    pub(super) q: Option<String>,
}

pub(super) async fn project_locations(
    State(st): State<AppState>,
    _user: AuthUser,
    Query(q): Query<ProjectLocationQuery>,
) -> ApiResult<Json<Vec<RefRow>>> {
    let q = q.q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let rows = sqlx::query_as::<_, RefRow>(
        "SELECT kode, nama FROM ref_kabupaten
          WHERE ($1::text IS NULL OR lower(f_unaccent(nama)) LIKE '%' || lower(f_unaccent($1)) || '%'
                 OR kode LIKE '%' || $1 || '%')
          ORDER BY kode LIMIT 25",
    )
    .bind(q)
    .fetch_all(&st.pool)
    .await?;
    Ok(Json(rows))
}
