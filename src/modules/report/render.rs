//! Report render pipeline: the LAP-2 / LAP-3 PDF sheet.

use super::*;

#[derive(Deserialize)]
pub(super) struct RenderBody {
    pub(super) jenis: Option<Value>,
    pub(super) nama_laporan: Option<Value>,
    pub(super) id_debitur: Option<String>,
    pub(super) id_kredit: Option<String>,
    #[serde(default)]
    pub(super) page_breaks: Vec<String>,
}

pub(super) async fn render(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(body): Json<RenderBody>,
) -> ApiResult<Response> {
    let kind = match body.jenis.as_ref() {
        None => {
            return Err(ApiError::validation("jenis wajib diisi.").field("jenis", "wajib diisi"));
        }
        Some(v) => value_kind(v).ok_or_else(|| {
            ApiError::validation("jenis harus ANALISA, LEGALITAS, atau UJICOBA.")
                .field("jenis", "tidak valid")
        })?,
    };
    let code = body
        .nama_laporan
        .as_ref()
        .and_then(value_code)
        .ok_or_else(|| {
            ApiError::validation("nama_laporan wajib diisi.").field("nama_laporan", "wajib diisi")
        })?;
    let debtor_id = required_nik(body.id_debitur, "id_debitur", 16)?;
    let credit_id = required_credit(body.id_kredit)?;

    serve(
        &st,
        &user,
        &headers,
        &code,
        Some(kind),
        &debtor_id,
        &credit_id,
        body.page_breaks,
    )
    .await
}

pub(super) async fn pdf_alias(
    State(st): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Path(code): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult<Response> {
    let kind = match q.get("jenis") {
        None => None,
        Some(s) => Some(normalize_kind(s).ok_or_else(|| {
            ApiError::validation("jenis harus ANALISA, LEGALITAS, atau UJICOBA.")
                .field("jenis", "tidak valid")
        })?),
    };
    let debtor_id = required_nik(q.get("id_debitur").cloned(), "id_debitur", 16)?;
    let credit_id = required_credit(q.get("id_kredit").cloned())?;

    serve(
        &st,
        &user,
        &headers,
        code.trim(),
        kind,
        &debtor_id,
        &credit_id,
        selected_from_query(&q),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn serve(
    st: &AppState,
    user: &AuthUser,
    headers: &HeaderMap,
    code: &str,
    kind: Option<i16>,
    debtor_id: &str,
    credit_id: &str,
    raw_pb: Vec<String>,
) -> ApiResult<Response> {
    let def = sqlx::query_as::<_, ReportDbRow>(
        "SELECT kode::smallint AS kode, jenis, nama, template_key, page_breaks
           FROM ref_laporan WHERE aktif AND kode=$1",
    )
    .bind(code)
    .fetch_optional(&st.pool)
    .await?
    .ok_or_else(|| ApiError::not_found("Laporan tidak ditemukan."))?;

    if let Some(j) = kind
        && j != def.jenis
    {
        return Err(ApiError::unprocessable("jenis tidak cocok dengan laporan.")
            .field("jenis", "tidak cocok dengan katalog"));
    }

    let selected = resolve_page_breaks(&raw_pb, &def.page_breaks.0)?;

    let template = def
        .template_key
        .as_deref()
        .ok_or_else(|| ApiError::conflict("Template laporan belum tersedia."))?;

    let debtor = sqlx::query_as::<_, DebtorInfo>(DEBTOR_SQL)
        .bind(debtor_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Debitur tidak ditemukan."))?;

    let credit = sqlx::query_as::<_, CreditInfo>(CREDIT_SQL)
        .bind(credit_id)
        .bind(debtor_id)
        .fetch_optional(&st.pool)
        .await?
        .ok_or_else(|| ApiError::not_found("Kredit tidak ditemukan."))?;

    let labels: Vec<String> = selected
        .iter()
        .filter_map(|f| {
            def.page_breaks
                .0
                .iter()
                .find(|p| &p.field == f)
                .map(|p| p.label.clone())
        })
        .collect();

    let code_str = def.kode.to_string();
    let doc = build_doc(
        &st.pool, &code_str, &def.nama, debtor_id, credit_id, &debtor, &credit, &labels,
    )
    .await;
    let pdf = doc.into_pdf();

    let entity_id = format!("{}|{}", def.kode, credit_id);
    audit::log(
        &st.pool,
        Some(user.id),
        &user.username,
        "PRINT",
        "laporan",
        Some(&entity_id),
        Some(json!({
            "kode": def.kode,
            "jenis": def.jenis,
            "id_debitur": debtor_id,
            "id_kredit": credit_id,
            "page_breaks": selected,
            "user_agent": headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()),
        })),
        audit::client_ip(headers).as_deref(),
    )
    .await?;

    let filename = sanitize_filename(&format!(
        "laporan-{}-{}-{}.pdf",
        def.kode, template, credit_id
    ));
    pdf_response(pdf, &filename)
}

pub(super) fn pdf_response(pdf: Vec<u8>, filename: &str) -> ApiResult<Response> {
    let cdisp = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| ApiError::internal("Nama berkas tidak valid."))?;
    let mut resp = pdf.into_response();
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    h.insert(header::CONTENT_DISPOSITION, cdisp);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}

pub(super) const DEBTOR_SQL: &str = "SELECT d.nama_sesuai_id AS nama, d.alamat, d.rt, d.rw,
        ds.nama AS desa, kc.nama AS kecamatan, kb.nama AS kabupaten, pv.nama AS provinsi
   FROM debitur d
   LEFT JOIN ref_desa ds ON ds.kode = d.kode_desa
   LEFT JOIN ref_kecamatan kc ON kc.kode = d.kode_kecamatan
   LEFT JOIN ref_kabupaten kb ON kb.kode = d.kode_kabupaten
   LEFT JOIN ref_provinsi pv ON pv.kode = d.kode_provinsi
  WHERE d.cif = $1";

pub(super) const CREDIT_SQL: &str = "SELECT status, plafon, jangka_waktu, jumlah_angsuran
   FROM permohonan_kredit
  WHERE id_kredit = $1 AND cif = $2 AND deleted_at IS NULL";

#[derive(sqlx::FromRow)]
pub(super) struct DebtorInfo {
    pub(super) nama: String,
    pub(super) alamat: Option<String>,
    pub(super) rt: String,
    pub(super) rw: String,
    pub(super) desa: Option<String>,
    pub(super) kecamatan: Option<String>,
    pub(super) kabupaten: Option<String>,
    pub(super) provinsi: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct CreditInfo {
    pub(super) status: String,
    pub(super) plafon: Decimal,
    pub(super) jangka_waktu: i16,
    pub(super) jumlah_angsuran: Decimal,
}

pub(super) fn full_address(d: &DebtorInfo) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(a) = d.alamat.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(a.to_string());
    }
    parts.push(format!("RT {} RW {}", d.rt, d.rw));
    for (label, value) in [
        ("Desa", &d.desa),
        ("Kec.", &d.kecamatan),
        ("Kab.", &d.kabupaten),
        ("Prov.", &d.provinsi),
    ] {
        if let Some(v) = value.as_deref().filter(|s| !s.is_empty()) {
            parts.push(format!("{label} {v}"));
        }
    }
    parts.join(", ")
}

type FinancialSummaryRow = (
    Option<Decimal>,
    Option<Decimal>,
    Option<Decimal>,
    Option<Decimal>,
    Option<String>,
);

#[allow(clippy::too_many_arguments)]
pub(super) async fn build_doc(
    pool: &PgPool,
    code: &str,
    report_name: &str,
    debtor_id: &str,
    credit_id: &str,
    debtor: &DebtorInfo,
    credit: &CreditInfo,
    labels: &[String],
) -> Doc {
    let mut d = Doc::new(format!("{code} - {report_name}"));
    d.kv("Debitur", &debtor.nama);
    d.kv("NIK", debtor_id);
    d.kv("Alamat", full_address(debtor));
    d.kv("Kredit", credit_id);
    d.kv("Plafon", format!("Rp {}", credit.plafon));
    d.kv("Jangka Waktu", format!("{} bulan", credit.jangka_waktu));
    d.kv("Angsuran", format!("Rp {}", credit.jumlah_angsuran));
    d.kv("Status", &credit.status);
    d.kv("Tanggal Cetak", Utc::now().format("%Y-%m-%d %H:%M:%S UTC"));

    d.blank();
    d.line("PAGE BREAKS");
    if labels.is_empty() {
        d.line("-");
    } else {
        for label in labels {
            d.line(format!("- {label}"));
        }
    }
    d.blank();

    match code {
        "10" => {
            d.line("ANALISA KEUANGAN");
            let row: Option<FinancialSummaryRow> = sqlx::query_as(
                "SELECT
                        (n.aktiva_kas + n.aktiva_simpanan_di_bank + n.aktiva_piutang
                         + n.aktiva_persediaan + n.aktiva_lainnya + n.aktiva_aset_tetap
                         - n.aktiva_aset_tetap_penyusutan) AS aktiva_total,
                        (n.pasiva_hutang_usaha + n.pasiva_hutang_bank + n.pasiva_modal
                         + n.pasiva_rugi_laba_tahun_sebelumnya) AS pasiva_total,
                        rc.laba_bersih, rc.kapasitas_tahunan, rc.status
                       FROM analisa_keuangan a
                       LEFT JOIN neraca n ON n.analisa_id = a.id
                       LEFT JOIN repayment_capacity rc ON rc.analisa_id = a.id
                      WHERE a.cif = $1 AND a.deleted_at IS NULL
                      ORDER BY (a.id_kredit = $2) DESC, a.id DESC
                      LIMIT 1",
            )
            .bind(debtor_id)
            .bind(credit_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            match row {
                Some((assets, liabilities, profit, capacity, status)) => {
                    d.kv("Total Aktiva", opt_rp(assets));
                    d.kv("Total Pasiva", opt_rp(liabilities));
                    d.kv("Laba Bersih", opt_rp(profit));
                    d.kv("Kapasitas Tahunan", opt_rp(capacity));
                    d.kv("Status Capacity", status.unwrap_or_else(|| "-".into()));
                }
                None => d.line("-"),
            }
        }
        "9" => {
            d.line("RESUME SLIK");
            let row: Option<(i64, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
                "SELECT count(*), COALESCE(SUM(plafon), 0), COALESCE(SUM(bakidebet), 0),
                        COALESCE(SUM(total_angsuran), 0),
                        COALESCE(SUM(tunggakan_pokok + tunggakan_bunga), 0)
                   FROM slik WHERE cif = $1 AND deleted_at IS NULL",
            )
            .bind(debtor_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            match row {
                Some((count, limit, balance, installment, arrears)) => {
                    d.kv("Jumlah Fasilitas", count);
                    d.kv("Total Plafon", format!("Rp {limit}"));
                    d.kv("Total Baki Debet", format!("Rp {balance}"));
                    d.kv("Total Angsuran", format!("Rp {installment}"));
                    d.kv("Total Tunggakan", format!("Rp {arrears}"));
                }
                None => d.line("-"),
            }
        }
        "32" => {
            d.line("SANDI KREDIT");
            let row: Option<(String, String, String, String, String, String)> = sqlx::query_as(
                "SELECT kd.nama, jk.nama, sk.nama, se.nama, gn.nama, op.nama
                   FROM sandi_kredit s
                   JOIN ref_kategori_debitur kd ON kd.kode = s.kategori_debitur
                   JOIN ref_jenis_kredit jk ON jk.kode = s.jenis_kredit
                   JOIN ref_sifat_kredit sk ON sk.kode = s.sifat_kredit
                   JOIN ref_sektor_ekonomi se ON se.kode = s.sektor_ekonomi
                   JOIN ref_golongan_nasabah gn ON gn.kode = s.golongan_nasabah
                   JOIN ref_orientasi_penggunaan op ON op.kode = s.orientasi_penggunaan
                  WHERE s.id_kredit = $1",
            )
            .bind(credit_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            match row {
                Some((category, kind, nature, sector, class, orientation)) => {
                    d.kv("Kategori Debitur", category);
                    d.kv("Jenis Kredit", kind);
                    d.kv("Sifat Kredit", nature);
                    d.kv("Sektor Ekonomi", sector);
                    d.kv("Golongan Nasabah", class);
                    d.kv("Orientasi Penggunaan", orientation);
                }
                None => d.line("-"),
            }
        }
        "36" => {
            d.line("LEMBAR PERTIMBANGAN KOMITE");
            let decision: Option<(String, i16)> = sqlx::query_as(
                "SELECT status, kewenangan FROM komite_putusan WHERE id_kredit = $1",
            )
            .bind(credit_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
            match decision {
                Some((status, authority)) => {
                    d.kv("Status Putusan", status);
                    d.kv("Kewenangan", authority);
                }
                None => d.line("-"),
            }
            let dispositions: Vec<(i16, i64)> = sqlx::query_as(
                "SELECT divisi, count(*) FROM komite_disposisi
                  WHERE id_kredit = $1 GROUP BY divisi ORDER BY divisi",
            )
            .bind(credit_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();
            if dispositions.is_empty() {
                d.kv("Disposisi", "-");
            } else {
                for (division, count) in dispositions {
                    let label = match division {
                        1 => "Bisnis",
                        2 => "Analis",
                        3 => "Risiko",
                        4 => "Legal",
                        9 => "Pemutus",
                        _ => "Lainnya",
                    };
                    d.kv(&format!("Disposisi {label}"), count);
                }
            }
        }
        _ => {}
    }
    d
}

pub(super) fn opt_rp(v: Option<Decimal>) -> String {
    match v {
        Some(v) => format!("Rp {v}"),
        None => "-".to_string(),
    }
}
