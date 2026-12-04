//! LCM-5 upload berkas.

use super::*;

pub(super) const MAX_BYTES: usize = 10_485_760;
pub(super) const MAX_FILES: usize = 10;

pub(super) struct PendingUpload {
    pub(super) nama_asli: String,
    pub(super) bytes: Vec<u8>,
    pub(super) kind: Kind,
    pub(super) sha256: String,
}

pub(super) async fn persist_document(
    st: &AppState,
    user: &AuthUser,
    credit_id: &str,
    category: &str,
    items: &[PendingUpload],
    written: &mut Vec<String>,
    ip: Option<&str>,
) -> ApiResult<Vec<Value>> {
    let mut tx = st.pool.begin().await?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let dup: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM komite_berkas WHERE id_kredit = $1 AND sha256 = $2 LIMIT 1",
        )
        .bind(credit_id)
        .bind(&item.sha256)
        .fetch_optional(&mut *tx)
        .await?;
        if dup.is_some() {
            return Err(ApiError::conflict("Berkas dengan isi yang sama sudah ada."));
        }

        let key = format!("komite/{credit_id}/{}.{}", Uuid::new_v4(), item.kind.ext());
        st.storage
            .put(&key, item.bytes.clone(), item.kind.mime())
            .await?;
        written.push(key.clone());

        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO komite_berkas
                 (id_kredit, kategori, nama_asli, path, mime, ukuran, sha256, diunggah_oleh)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
             RETURNING id",
        )
        .bind(credit_id)
        .bind(category)
        .bind(&item.nama_asli)
        .bind(&key)
        .bind(item.kind.mime())
        .bind(item.bytes.len() as i64)
        .bind(&item.sha256)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;

        audit::log(
            &mut *tx,
            Some(user.id),
            &user.username,
            "UPLOAD",
            "komite_berkas",
            Some(&id.to_string()),
            Some(json!({
                "kategori": category,
                "nama_asli": &item.nama_asli,
                "ukuran": item.bytes.len() as i64,
                "sha256": &item.sha256,
            })),
            ip,
        )
        .await?;

        out.push(json!({
            "id": id,
            "kategori": category,
            "nama_asli": item.nama_asli,
            "ukuran": item.bytes.len() as i64,
            "mime": item.kind.mime(),
        }));
    }
    tx.commit().await?;
    Ok(out)
}

pub(super) async fn upload_document(
    State(st): State<AppState>,
    user: AuthUser,
    Path(credit_id): Path<String>,
    headers: HeaderMap,
    mut mp: Multipart,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let head: Option<(String, String)> = sqlx::query_as(
        "SELECT kp.status, pk.kode_kantor
           FROM komite_putusan kp
           JOIN permohonan_kredit pk USING (id_kredit)
          WHERE kp.id_kredit = $1",
    )
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?;
    let Some((status, office_code)) = head else {
        return Err(ApiError::not_found("Kredit komite tidak ditemukan."));
    };
    if !can_see(&user, &office_code) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }
    if status == "REALIZED" {
        return Err(ApiError::conflict("Kredit sudah direalisasikan."));
    }
    if user.role == "AUDITOR" {
        return Err(ApiError::forbidden("AUDITOR hanya boleh membaca."));
    }

    let mut category: Option<String> = None;
    let mut raw_files: Vec<(Option<String>, Vec<u8>)> = Vec::new();
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|_| ApiError::validation("Body multipart tidak valid."))?
    {
        let name = field.name().map(str::to_owned).unwrap_or_default();
        match name.as_str() {
            "kategori" => {
                category = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::validation("Gagal membaca kategori."))?,
                );
            }
            "files" | "files[]" => {
                let fname = field.file_name().map(str::to_owned);
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| ApiError::validation("Gagal membaca file."))?;
                raw_files.push((fname, bytes.to_vec()));
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let category = category
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiError::validation("kategori wajib diisi.").field("kategori", "wajib diisi")
        })?;
    if !matches!(category.as_str(), "DOKUMEN" | "FOTO") {
        return Err(ApiError::validation("kategori harus DOKUMEN atau FOTO.")
            .field("kategori", "harus DOKUMEN atau FOTO"));
    }
    if raw_files.is_empty() || raw_files.len() > MAX_FILES {
        return Err(ApiError::validation("files wajib 1..10.").field("files", "wajib 1..10 file"));
    }

    let mut items = Vec::with_capacity(raw_files.len());
    let mut seen = HashSet::new();
    for (name, bytes) in raw_files {
        if bytes.is_empty() {
            return Err(ApiError::validation("File kosong.").field("files", "file kosong"));
        }
        if bytes.len() > MAX_BYTES {
            return Err(ApiError::validation("Ukuran file maksimal 10 MB.")
                .field("files", "maksimal 10485760 byte"));
        }
        let kind = sniff(&bytes).ok_or_else(|| {
            ApiError::validation("Tipe file tidak didukung.")
                .field("files", "magic bytes tidak dikenal")
        })?;
        match category.as_str() {
            "DOKUMEN" if kind != Kind::Pdf => {
                return Err(ApiError::validation("DOKUMEN hanya application/pdf.")
                    .field("files", "harus PDF"));
            }
            "FOTO" if !matches!(kind, Kind::Jpeg | Kind::Png) => {
                return Err(ApiError::validation("FOTO hanya JPEG atau PNG.")
                    .field("files", "harus JPEG/PNG"));
            }
            _ => {}
        }
        let original_name = safe_file_name(name.as_deref(), kind.ext())?;
        let sha256 = sha256_hex(&bytes);
        if !seen.insert(sha256.clone()) {
            return Err(ApiError::conflict("Berkas duplikat dalam permintaan."));
        }
        items.push(PendingUpload {
            nama_asli: original_name,
            bytes,
            kind,
            sha256,
        });
    }

    let ip = audit::client_ip(&headers);
    let mut written = Vec::new();
    let result = persist_document(
        &st,
        &user,
        &credit_id,
        &category,
        &items,
        &mut written,
        ip.as_deref(),
    )
    .await;
    if result.is_err() {
        for key in written {
            st.storage.delete(&key).await;
        }
    }
    let out = result?;
    Ok((StatusCode::CREATED, Json(json!({"items": out}))))
}
