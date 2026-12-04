//! SLK-6: CSV import.

use super::*;

pub(super) async fn read_csv(mut mp: Multipart) -> ApiResult<Vec<u8>> {
    let mut bytes: Option<Vec<u8>> = None;
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|_| ApiError::validation("Body multipart tidak valid."))?
    {
        let wanted =
            matches!(field.name(), Some("file") | Some("csv")) || field.file_name().is_some();
        let chunk = field
            .bytes()
            .await
            .map_err(|_| ApiError::validation("Gagal membaca file CSV."))?;
        if wanted && bytes.is_none() {
            bytes = Some(chunk.to_vec());
        }
    }
    bytes
        .filter(|b| !b.is_empty())
        .ok_or_else(|| bad("file", "CSV wajib diunggah"))
}

pub(super) async fn import_csv(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Query(q): Query<IdQuery>,
    mp: Multipart,
) -> ApiResult<Json<Value>> {
    user.require_role(&["AO", "ANALIS"])?;
    let credit_id = non_empty(q.id_kredit).ok_or_else(|| bad("id_kredit", "wajib diisi"))?;
    let (cif, office_code) = credit_ctx(&st.pool, &credit_id).await?;
    if !user.can_see_office(&office_code) {
        return Err(ApiError::forbidden("Kredit di luar kantor Anda."));
    }

    let bytes = read_csv(mp).await?;
    if bytes.len() > MAX_CSV_BYTES {
        return Err(bad("file", "maksimal 10 MB"));
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("").trim_start_matches('\u{feff}');
    let parsed = csv_split(header);
    let head: Vec<&str> = parsed.iter().map(|f| f.trim()).collect();
    if head != CSV_HEADER {
        return Err(bad("file", "header CSV tidak sesuai"));
    }

    let ljk: HashSet<String> = sqlx::query_scalar::<_, String>("SELECT kode FROM ref_ljk")
        .fetch_all(&st.pool)
        .await?
        .into_iter()
        .collect();

    let mut rows: Vec<(usize, SlikInput)> = Vec::new();
    for (i, line) in lines.enumerate() {
        let line_number = i + 2;
        if line.trim().is_empty() {
            continue;
        }
        let f = csv_split(line);
        if f.len() != CSV_HEADER.len() {
            return Err(row_err(
                line_number,
                format!("jumlah kolom harus {}", CSV_HEADER.len()),
            ));
        }
        let input = row_input(&f).map_err(|m| row_err(line_number, m))?;
        validate(&input, true).map_err(|e| row_err(line_number, e.message))?;
        if !ljk.contains(&input.kode_ljk) {
            return Err(row_err(line_number, "kode_ljk tidak ditemukan"));
        }
        rows.push((line_number, input));
    }

    let ip = audit::client_ip(&headers);
    let mut tx = st.pool.begin().await?;
    for (line_number, input) in &rows {
        let res = sqlx::query_as::<_, (i64,)>(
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
        .await;

        let id: i64 = match res {
            Ok(row) => row.0,
            Err(sqlx::Error::Database(db)) => {
                let msg = match db.code().as_deref() {
                    Some("23505") => "duplikat (id_kredit,kode_ljk,nomor_pinjaman)",
                    Some("23503") => "referensi tidak valid",
                    Some("23514") => "aturan bisnis tidak terpenuhi",
                    _ => "gagal menyimpan baris",
                };
                return Err(row_err(*line_number, msg));
            }
            Err(_) => return Err(row_err(*line_number, "gagal menyimpan baris")),
        };

        audit::log(
            &mut *tx,
            Some(user.id),
            &user.username,
            "CREATE",
            "slik",
            Some(&id.to_string()),
            Some(audit_payload(input)),
            ip.as_deref(),
        )
        .await?;
    }
    tx.commit().await?;

    Ok(Json(json!({ "inserted": rows.len(), "failed": [] })))
}
