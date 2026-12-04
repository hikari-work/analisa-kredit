//! LCM-2 detail.

use super::*;

#[derive(sqlx::FromRow)]
pub(super) struct HeaderRow {
    pub(super) id_kredit: String,
    pub(super) cif: String,
    pub(super) nama: String,
    pub(super) alamat: Option<String>,
    pub(super) pekerjaan: Option<String>,
    pub(super) detail_pekerjaan: Option<String>,
    pub(super) lama_bekerja_tahun: Option<i16>,
    pub(super) kode_kantor: String,
    pub(super) tanggal_ajuan: NaiveDate,
    pub(super) tipe_label: String,
    pub(super) status_pinjaman_label: String,
    pub(super) plafon: Decimal,
    pub(super) jangka_waktu: i16,
    pub(super) suku_bunga: Decimal,
    pub(super) sistem_angsuran: String,
    pub(super) provisi: Decimal,
    pub(super) tujuan_penggunaan: String,
    pub(super) kewenangan: i16,
    pub(super) status: String,
    pub(super) decided_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
pub(super) struct CollateralRow {
    pub(super) jenis_nama: String,
    pub(super) pengikatan: String,
    pub(super) nilai_pasar: Decimal,
    pub(super) nilai_bank: Decimal,
    pub(super) nilai_appraisal_pasar: Decimal,
    pub(super) nilai_appraisal_likuidasi: Decimal,
    pub(super) nomor_sertifikat: Option<String>,
    pub(super) luas_tanah: Option<Decimal>,
    pub(super) tanah_atas_nama: Option<String>,
    pub(super) tanah_alamat: Option<String>,
    pub(super) nilai_njop: Option<Decimal>,
    pub(super) nilai_model_a: Option<Decimal>,
    pub(super) nomor_polisi: Option<String>,
    pub(super) merk: Option<String>,
    pub(super) kendaraan_tipe: Option<String>,
    pub(super) tahun_pembuatan: Option<i16>,
    pub(super) kios_nomor: Option<String>,
    pub(super) kios_lokasi: Option<String>,
    pub(super) sk_nomor: Option<String>,
    pub(super) sk_atas_nama: Option<String>,
    pub(super) nomor_rekening: Option<String>,
    pub(super) cc_atas_nama: Option<String>,
    pub(super) nominal_blokir: Option<Decimal>,
}

#[derive(sqlx::FromRow)]
pub(super) struct SlikRow {
    pub(super) ljk: String,
    pub(super) bakidebet: Decimal,
    pub(super) jangka_waktu: Option<i16>,
    pub(super) angsuran: Decimal,
    pub(super) kualitas: String,
    pub(super) tunggakan: Decimal,
    pub(super) keterangan: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct DeviationRow {
    pub(super) penyimpangan: String,
    pub(super) ketentuan: String,
    pub(super) dasar_pertimbangan: String,
    pub(super) urut: i16,
}

#[derive(sqlx::FromRow)]
pub(super) struct DispositionRow {
    pub(super) id: i64,
    pub(super) divisi: i16,
    pub(super) keputusan: i16,
    pub(super) catatan: String,
    pub(super) syarat_covenant: Option<String>,
    pub(super) pemutus_nama: String,
    pub(super) pemutus_jabatan: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
pub(super) struct DocumentRow {
    pub(super) id: Uuid,
    pub(super) kategori: String,
    pub(super) nama_asli: String,
    pub(super) ukuran: i64,
    pub(super) mime: String,
    pub(super) keterangan: Option<String>,
    pub(super) petugas: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

pub(super) fn opt_str(o: &Option<String>) -> &str {
    o.as_deref().unwrap_or("")
}

pub(super) fn opt_dec(o: &Option<Decimal>) -> String {
    o.map(|d| d.to_string()).unwrap_or_default()
}

pub(super) fn collateral_description(r: &CollateralRow) -> String {
    if let Some(no) = &r.nomor_sertifikat {
        let mut s = format!(
            "{} No. {} Luas {} M2 Atas Nama {}",
            r.jenis_nama,
            no,
            opt_dec(&r.luas_tanah),
            opt_str(&r.tanah_atas_nama)
        );
        if let Some(al) = &r.tanah_alamat
            && !al.is_empty()
        {
            s.push_str(" Lokasi di ");
            s.push_str(al);
        }
        return s;
    }
    if let Some(np) = &r.nomor_polisi {
        return format!(
            "{} {} {} {} ({})",
            r.jenis_nama,
            opt_str(&r.merk),
            opt_str(&r.kendaraan_tipe),
            np,
            r.tahun_pembuatan.map(|t| t.to_string()).unwrap_or_default()
        );
    }
    if let Some(no) = &r.kios_nomor {
        return format!(
            "{} Nomor {} Lokasi {}",
            r.jenis_nama,
            no,
            opt_str(&r.kios_lokasi)
        );
    }
    if let Some(no) = &r.sk_nomor {
        return format!(
            "{} Nomor {} Atas Nama {}",
            r.jenis_nama,
            no,
            opt_str(&r.sk_atas_nama)
        );
    }
    if let Some(no) = &r.nomor_rekening {
        return format!(
            "{} Rekening {} Atas Nama {} Nominal {}",
            r.jenis_nama,
            no,
            opt_str(&r.cc_atas_nama),
            opt_dec(&r.nominal_blokir)
        );
    }
    r.jenis_nama.clone()
}

pub(super) async fn committee_detail(
    State(st): State<AppState>,
    user: AuthUser,
    Path(credit_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let header = sqlx::query_as::<_, HeaderRow>(
        "SELECT pk.id_kredit,
                pk.cif,
                COALESCE(d.nama_lengkap, d.nama_sesuai_id) AS nama,
                d.alamat,
                d.pekerjaan,
                d.detail_pekerjaan,
                d.lama_bekerja_tahun,
                pk.kode_kantor,
                pk.tanggal_ajuan,
                COALESCE(t.nama, pk.tipe_kredit::text) AS tipe_label,
                COALESCE(sp.nama, pk.status_pinjaman::text) AS status_pinjaman_label,
                pk.plafon,
                pk.jangka_waktu,
                pk.suku_bunga,
                pk.sistem_angsuran,
                pk.provisi,
                pk.tujuan_penggunaan,
                kp.kewenangan,
                kp.status,
                kp.decided_at
           FROM permohonan_kredit pk
           JOIN debitur d ON d.cif = pk.cif
           JOIN komite_putusan kp USING (id_kredit)
           LEFT JOIN ref_opsi t ON t.domain = 'tipe_kredit' AND t.kode = pk.tipe_kredit::text
           LEFT JOIN ref_opsi sp ON sp.domain = 'status_pinjaman' AND sp.kode = pk.status_pinjaman::text
          WHERE pk.id_kredit = $1 AND pk.deleted_at IS NULL",
    )
    .bind(&credit_id)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Kredit komite tidak ditemukan."))?;

    if !can_see(&user, &header.kode_kantor) {
        return Err(ApiError::forbidden("Di luar scope kantor Anda."));
    }

    let collateral_rows = sqlx::query_as::<_, CollateralRow>(
        "SELECT j.nama AS jenis_nama,
                ak.pengikatan,
                a.nilai_pasar,
                a.nilai_bank,
                a.nilai_appraisal_pasar,
                a.nilai_appraisal_likuidasi,
                at.nomor_sertifikat,
                at.luas_tanah,
                at.atas_nama AS tanah_atas_nama,
                at.alamat AS tanah_alamat,
                at.nilai_njop,
                at.nilai_model_a,
                kd.nomor_polisi,
                kd.merk,
                kd.tipe AS kendaraan_tipe,
                kd.tahun_pembuatan,
                ks.nomor AS kios_nomor,
                ks.lokasi AS kios_lokasi,
                sk.nomor AS sk_nomor,
                sk.atas_nama AS sk_atas_nama,
                cc.nomor_rekening,
                cc.atas_nama AS cc_atas_nama,
                cc.nominal_blokir
           FROM agunan a
           JOIN agunan_kredit ak ON ak.id_agunan = a.id_agunan AND ak.id_kredit = $1
           JOIN ref_jenis_agunan j ON j.kode = a.kode_jenis
           LEFT JOIN agunan_tanah at ON at.id_agunan = a.id_agunan
           LEFT JOIN agunan_kendaraan kd ON kd.id_agunan = a.id_agunan
           LEFT JOIN agunan_kios ks ON ks.id_agunan = a.id_agunan
           LEFT JOIN agunan_sk sk ON sk.id_agunan = a.id_agunan
           LEFT JOIN agunan_cash_collateral cc ON cc.id_agunan = a.id_agunan
          WHERE a.deleted_at IS NULL
          ORDER BY a.id_agunan",
    )
    .bind(&credit_id)
    .fetch_all(&st.pool)
    .await?;

    let mut total_market_value = Decimal::ZERO;
    let mut total_bank_value = Decimal::ZERO;
    let collateral: Vec<Value> = collateral_rows
        .iter()
        .map(|r| {
            total_market_value += r.nilai_pasar;
            total_bank_value += r.nilai_bank;
            json!({
                "uraian": collateral_description(r),
                "internal": {
                    "harga_pasar": f64v(r.nilai_pasar),
                    "harga_bank": f64v(r.nilai_bank),
                    "pengikatan": r.pengikatan,
                },
                "penilai_independen": {
                    "harga_pasar": f64v(r.nilai_appraisal_pasar),
                    "harga_likuidasi": f64v(r.nilai_appraisal_likuidasi),
                },
                "informasi_lain": {
                    "njop": r.nilai_njop.map(f64v),
                    "model_a": r.nilai_model_a.map(f64v),
                },
            })
        })
        .collect();

    let slik_rows = sqlx::query_as::<_, SlikRow>(
        "SELECT l.nama AS ljk,
                s.bakidebet,
                s.jangka_waktu,
                s.total_angsuran AS angsuran,
                s.kualitas,
                (s.tunggakan_pokok + s.tunggakan_bunga) AS tunggakan,
                s.keterangan
           FROM slik s
           JOIN ref_ljk l ON l.kode = s.kode_ljk
          WHERE s.cif = $1 AND s.deleted_at IS NULL
          ORDER BY s.id",
    )
    .bind(&header.cif)
    .fetch_all(&st.pool)
    .await?;

    let mut total_outstanding = Decimal::ZERO;
    let mut total_installment = Decimal::ZERO;
    let mut total_arrears = Decimal::ZERO;
    let mut slik_lines = Vec::with_capacity(slik_rows.len());
    for s in slik_rows {
        total_outstanding += s.bakidebet;
        total_installment += s.angsuran;
        total_arrears += s.tunggakan;
        slik_lines.push(json!({
            "ljk": s.ljk,
            "baki_debet": f64v(s.bakidebet),
            "jangka_waktu": s.jangka_waktu,
            "angsuran": f64v(s.angsuran),
            "kolektibilitas": quality_code(&s.kualitas),
            "tunggakan": f64v(s.tunggakan),
            "keterangan": s.keterangan,
        }));
    }

    let deviations: Vec<Value> = sqlx::query_as::<_, DeviationRow>(
        "SELECT penyimpangan, ketentuan, dasar_pertimbangan, urut
           FROM deviasi_kebijakan
          WHERE id_kredit = $1 AND deleted_at IS NULL
          ORDER BY urut, id",
    )
    .bind(&credit_id)
    .fetch_all(&st.pool)
    .await?
    .into_iter()
    .map(|d| {
        json!({
            "penyimpangan": d.penyimpangan,
            "ketentuan": d.ketentuan,
            "dasar_pertimbangan": d.dasar_pertimbangan,
            "urut": d.urut,
        })
    })
    .collect();

    let disposition_rows = sqlx::query_as::<_, DispositionRow>(
        "SELECT id, divisi, keputusan, catatan, syarat_covenant,
                pemutus_nama, pemutus_jabatan, created_at
           FROM komite_disposisi
          WHERE id_kredit = $1
          ORDER BY created_at, id",
    )
    .bind(&credit_id)
    .fetch_all(&st.pool)
    .await?;

    let mut groups: Vec<(i16, Vec<Value>)> = Vec::new();
    for d in disposition_rows {
        let div = d.divisi;
        let item = json!({
            "id": d.id,
            "keputusan": d.keputusan,
            "keputusan_label": decision_label(d.keputusan),
            "catatan": d.catatan,
            "syarat_covenant": d.syarat_covenant,
            "pemutus_nama": d.pemutus_nama,
            "pemutus_jabatan": d.pemutus_jabatan,
            "created_at": d.created_at,
        });
        match groups.iter_mut().find(|(g, _)| *g == div) {
            Some((_, items)) => items.push(item),
            None => groups.push((div, vec![item])),
        }
    }
    groups.sort_by_key(|(div, _)| *div);
    let dispositions: Vec<Value> = groups
        .into_iter()
        .map(|(div, items)| json!({"divisi": div, "label": division_label(div), "items": items}))
        .collect();

    let document_rows = sqlx::query_as::<_, DocumentRow>(
        "SELECT b.id, b.kategori, b.nama_asli, b.ukuran, b.mime, b.keterangan,
                u.nama AS petugas, b.created_at
           FROM komite_berkas b
           LEFT JOIN pengguna u ON u.id = b.diunggah_oleh
          WHERE b.id_kredit = $1 AND b.deleted_at IS NULL
          ORDER BY b.created_at, b.id",
    )
    .bind(&credit_id)
    .fetch_all(&st.pool)
    .await?;

    let mut documents = Vec::new();
    let mut photos = Vec::new();
    for b in document_rows {
        let item = json!({
            "id": b.id,
            "nama_asli": b.nama_asli,
            "ukuran": b.ukuran,
            "mime": b.mime,
            "keterangan": b.keterangan,
            "petugas": b.petugas,
            "created_at": b.created_at,
        });
        if b.kategori == "FOTO" {
            photos.push(item);
        } else {
            documents.push(item);
        }
    }

    let occupation_description = match (&header.detail_pekerjaan, &header.pekerjaan) {
        (Some(d), _) => d.clone(),
        (None, Some(p)) => p.clone(),
        _ => String::new(),
    };

    Ok(Json(json!({
        "id_kredit": header.id_kredit,
        "debitur": {
            "id_debitur": header.cif,
            "nama": header.nama,
            "alamat": header.alamat,
        },
        "pekerjaan": {
            "uraian": occupation_description,
            "lama_tahun": header.lama_bekerja_tahun,
        },
        "pinjaman": {
            "tanggal_ajuan": header.tanggal_ajuan,
            "produk": header.tipe_label,
            "status_pinjaman": header.status_pinjaman_label,
            "plafon": f64v(header.plafon),
            "jangka_waktu": header.jangka_waktu,
            "suku_bunga": f64v(header.suku_bunga),
            "sistem_angsuran": header.sistem_angsuran,
            "provisi": f64v(header.provisi),
            "tujuan_penggunaan": header.tujuan_penggunaan,
        },
        "agunan": collateral,
        "total_harga_pasar": f64v(total_market_value),
        "total_harga_bank": f64v(total_bank_value),
        "slik": {
            "baris": slik_lines,
            "total_baki_debet": f64v(total_outstanding),
            "total_angsuran": f64v(total_installment),
            "total_tunggakan": f64v(total_arrears),
        },
        "deviasi": deviations,
        "putusan": {
            "kewenangan": header.kewenangan,
            "status": header.status,
            "decided_at": header.decided_at,
        },
        "disposisi": dispositions,
        "berkas": {
            "dokumen": documents,
            "foto": photos,
        },
    })))
}
