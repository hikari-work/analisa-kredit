//! Upload path: parent check, multipart reading, storage write, and row insert.

use super::*;

pub(super) async fn parent_exists(st: &AppState, g: &Group) -> ApiResult<()> {
    let found: Option<(i32,)> = match g.entitas.as_str() {
        "DEBITUR" => {
            sqlx::query_as("SELECT 1 FROM debitur WHERE cif=$1")
                .bind(&g.entitas_id)
                .fetch_optional(&st.pool)
                .await?
        }
        "KREDIT" => {
            sqlx::query_as(
                "SELECT 1 FROM permohonan_kredit WHERE id_kredit=$1 AND deleted_at IS NULL",
            )
            .bind(&g.entitas_id)
            .fetch_optional(&st.pool)
            .await?
        }
        "AGUNAN" => {
            sqlx::query_as("SELECT 1 FROM agunan WHERE id_agunan=$1 AND deleted_at IS NULL")
                .bind(&g.entitas_id)
                .fetch_optional(&st.pool)
                .await?
        }
        _ => None,
    };
    match found {
        Some(_) => Ok(()),
        None => Err(ApiError::not_found("Entitas induk tidak ditemukan.")
            .field("entitas_id", "tidak ditemukan")),
    }
}

#[derive(Default)]
pub(super) struct UploadParts {
    pub(super) file: Option<Vec<u8>>,
    pub(super) keterangan: Option<String>,
}

pub(super) async fn read_multipart(mut mp: Multipart) -> ApiResult<UploadParts> {
    let mut parts = UploadParts::default();
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|_| ApiError::validation("Body multipart tidak valid."))?
    {
        let name = field.name().map(str::to_owned);
        match name.as_deref() {
            Some("file") => {
                let bytes = field.bytes().await.map_err(|_| {
                    ApiError::validation("Gagal membaca file.").field("file", "gagal dibaca")
                })?;
                parts.file = Some(bytes.to_vec());
            }
            Some("keterangan") => {
                let text = field.text().await.map_err(|_| {
                    ApiError::validation("Gagal membaca keterangan.")
                        .field("keterangan", "gagal dibaca")
                })?;
                parts.keterangan = Some(text);
            }
            _ => {
                field
                    .bytes()
                    .await
                    .map_err(|_| ApiError::validation("Body multipart tidak valid."))?;
            }
        }
    }
    Ok(parts)
}

pub(super) async fn upload_impl(
    st: &AppState,
    user: &AuthUser,
    g: &Group,
    mp: Multipart,
) -> ApiResult<(StatusCode, Json<PhotoItem>)> {
    user.require_role(&["AO", "ANALIS"])?;
    parent_exists(st, g).await?;

    let parts = read_multipart(mp).await?;

    let description = required(parts.keterangan, "keterangan")?;
    if description.chars().count() > 255 {
        return Err(ApiError::validation("keterangan maksimal 255 karakter.")
            .field("keterangan", "maksimal 255 karakter"));
    }

    let bytes = parts
        .file
        .filter(|b| !b.is_empty())
        .ok_or_else(|| ApiError::validation("File wajib diunggah.").field("file", "wajib diisi"))?;
    if bytes.len() > MAX_BYTES {
        return Err(ApiError::validation("Ukuran file maksimal 10 MB.")
            .field("file", "maksimal 10485760 byte"));
    }

    let kind = sniff(&bytes).ok_or_else(|| {
        ApiError::validation("Tipe file tidak didukung (JPEG/PNG/PDF).")
            .field("file", "magic bytes tidak dikenal")
    })?;

    let now = Utc::now();
    let yyyy = now.format("%Y").to_string();
    let mm = now.format("%m").to_string();
    let key = format!("foto/{yyyy}/{mm}/{}.{}", Uuid::new_v4(), kind.ext());
    let size = bytes.len() as i64;
    st.storage.put(&key, bytes, kind.mime()).await?;
    let mut tx = st.pool.begin().await?;
    let inserted = sqlx::query_as::<_, (i64, DateTime<Utc>)>(
        "INSERT INTO foto
             (entitas, entitas_id, kategori, jenis_usaha, id_kredit,
              path, mime, size_bytes, keterangan, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
         RETURNING id, created_at",
    )
    .bind(&g.entitas)
    .bind(&g.entitas_id)
    .bind(&g.kategori)
    .bind(g.jenis_usaha)
    .bind(g.id_kredit.as_deref())
    .bind(&key)
    .bind(kind.mime())
    .bind(size)
    .bind(&description)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await;

    let (id, created_at) = match inserted {
        Ok(v) => v,
        Err(e) => {
            st.storage.delete(&key).await;
            return Err(e.into());
        }
    };

    let id_str = id.to_string();
    let audit_payload = json!({
        "entitas": g.entitas,
        "entitas_id": g.entitas_id,
        "kategori": g.kategori,
        "mime": kind.mime(),
        "size_bytes": size,
    });
    if let Err(e) = audit::log(
        &mut *tx,
        Some(user.id),
        &user.username,
        "UPLOAD",
        "foto",
        Some(id_str.as_str()),
        Some(audit_payload),
        None,
    )
    .await
    {
        st.storage.delete(&key).await;
        return Err(e.into());
    }
    if let Err(e) = tx.commit().await {
        st.storage.delete(&key).await;
        return Err(e.into());
    }

    let item = PhotoItem {
        id,
        entitas: g.entitas.clone(),
        entitas_id: g.entitas_id.clone(),
        kategori: g.kategori.clone(),
        jenis_usaha: g.jenis_usaha,
        id_kredit: g.id_kredit.clone(),
        url: format!("/api/v1/foto/{id}/file"),
        mime: kind.mime().to_string(),
        size_bytes: size,
        keterangan: description,
        kesimpulan: None,
        lokasi: None,
        latitude: None,
        longitude: None,
        urutan: 1,
        created_by: user.id,
        created_at,
    };
    Ok((StatusCode::CREATED, Json(item)))
}
