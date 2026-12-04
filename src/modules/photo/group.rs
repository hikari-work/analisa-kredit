//! Group identity and request filters. Mirrors the foto_kategori_shape CHECK in 0008.

use super::*;

pub(super) const MAX_BYTES: usize = 10_485_760;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GroupQuery {
    pub entitas: Option<String>,
    pub entitas_id: Option<String>,
    pub kategori: Option<String>,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub entitas: String,
    pub entitas_id: String,
    pub kategori: String,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub entitas: Option<String>,
    pub entitas_id: Option<String>,
    pub kategori: Option<String>,
    pub jenis_usaha: Option<i16>,
    pub id_kredit: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

impl ListQuery {
    pub fn filters(&self) -> GroupQuery {
        GroupQuery {
            entitas: self.entitas.clone(),
            entitas_id: self.entitas_id.clone(),
            kategori: self.kategori.clone(),
            jenis_usaha: self.jenis_usaha,
            id_kredit: self.id_kredit.clone(),
        }
    }
}

pub fn required(value: Option<String>, field: &str) -> ApiResult<String> {
    match value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        Some(s) => Ok(s),
        None => Err(
            ApiError::validation(format!("Parameter {field} wajib diisi."))
                .field(field, "wajib diisi"),
        ),
    }
}

pub fn is_entity(s: &str) -> bool {
    matches!(s, "DEBITUR" | "KREDIT" | "AGUNAN")
}

pub fn is_category(s: &str) -> bool {
    matches!(s, "RUMAH" | "USAHA" | "SURVEI" | "REALISASI" | "AGUNAN")
}

pub fn check_shape(g: &Group) -> Result<(), (&'static str, &'static str)> {
    let n = g.entitas_id.chars().count();
    if n == 0 || n > 64 {
        return Err(("entitas_id", "panjang 1..64 karakter"));
    }
    match g.kategori.as_str() {
        "RUMAH" => {
            if g.entitas != "DEBITUR" {
                return Err(("entitas", "RUMAH harus entitas DEBITUR"));
            }
            if g.jenis_usaha.is_some() {
                return Err(("jenis_usaha", "RUMAH tidak memakai jenis_usaha"));
            }
            if g.id_kredit.is_some() {
                return Err(("id_kredit", "RUMAH tidak memakai id_kredit"));
            }
        }
        "USAHA" => {
            if g.entitas != "DEBITUR" {
                return Err(("entitas", "USAHA harus entitas DEBITUR"));
            }
            match g.jenis_usaha {
                Some(v) if (1..=10).contains(&v) => {}
                _ => return Err(("jenis_usaha", "wajib 1..10 untuk USAHA")),
            }
            if g.id_kredit.is_some() {
                return Err(("id_kredit", "USAHA tidak memakai id_kredit"));
            }
        }
        "SURVEI" | "REALISASI" => {
            if g.entitas != "KREDIT" {
                return Err(("entitas", "SURVEI/REALISASI harus entitas KREDIT"));
            }
            if g.jenis_usaha.is_some() {
                return Err(("jenis_usaha", "SURVEI/REALISASI tidak memakai jenis_usaha"));
            }
            match g.id_kredit.as_deref() {
                Some(k) if k == g.entitas_id => {}
                _ => return Err(("id_kredit", "harus sama dengan entitas_id")),
            }
        }
        "AGUNAN" => {
            if g.entitas != "AGUNAN" {
                return Err(("entitas", "kategori AGUNAN harus entitas AGUNAN"));
            }
            if g.jenis_usaha.is_some() {
                return Err(("jenis_usaha", "AGUNAN tidak memakai jenis_usaha"));
            }
            if g.id_kredit.is_some() {
                return Err(("id_kredit", "AGUNAN tidak memakai id_kredit"));
            }
        }
        _ => return Err(("kategori", "nilai tidak dikenal")),
    }
    Ok(())
}

pub fn normalize_group(q: &GroupQuery) -> ApiResult<Group> {
    let entity = required(q.entitas.clone(), "entitas")?;
    let entity_id = required(q.entitas_id.clone(), "entitas_id")?;
    let category = required(q.kategori.clone(), "kategori")?;
    let mut credit_id = q
        .id_kredit
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if matches!(category.as_str(), "SURVEI" | "REALISASI") && credit_id.is_none() {
        credit_id = Some(entity_id.clone());
    }
    let g = Group {
        entitas: entity,
        entitas_id: entity_id,
        kategori: category,
        jenis_usaha: q.jenis_usaha,
        id_kredit: credit_id,
    };
    check_shape(&g).map_err(|(f, m)| ApiError::validation(m).field(f, m))?;
    Ok(g)
}

pub fn check_filters(q: &GroupQuery) -> ApiResult<()> {
    if let Some(e) = q.entitas.as_deref()
        && !is_entity(e)
    {
        return Err(ApiError::validation("entitas tidak valid.").field("entitas", "tidak valid"));
    }
    if let Some(k) = q.kategori.as_deref() {
        if !is_category(k) {
            return Err(
                ApiError::validation("kategori tidak valid.").field("kategori", "tidak valid")
            );
        }
        let has_id = q
            .entitas_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some();
        if !has_id {
            return Err(
                ApiError::validation("entitas_id wajib bila kategori diisi.")
                    .field("entitas_id", "wajib diisi"),
            );
        }
    }
    if let Some(n) = q.jenis_usaha {
        if !(1..=10).contains(&n) {
            return Err(ApiError::validation("jenis_usaha harus 1..10.")
                .field("jenis_usaha", "harus 1..10"));
        }
        if q.kategori.as_deref() != Some("USAHA") {
            return Err(
                ApiError::validation("jenis_usaha hanya untuk kategori USAHA.")
                    .field("jenis_usaha", "hanya untuk USAHA"),
            );
        }
    }
    if let Some(k) = q.id_kredit.as_deref()
        && k.trim().is_empty()
    {
        return Err(
            ApiError::validation("id_kredit tidak valid.").field("id_kredit", "tidak valid")
        );
    }
    Ok(())
}

pub fn can_write(user: &AuthUser, created_by: Uuid) -> bool {
    matches!(user.role.as_str(), "ADMIN" | "AO" | "ANALIS") || user.id == created_by
}

pub fn page_of(page: Option<i64>, per_page: Option<i64>) -> ApiResult<Page> {
    let page = page.unwrap_or(1);
    let per_page = per_page.unwrap_or(25);
    if page < 1 {
        return Err(ApiError::validation("page minimal 1.").field("page", "minimal 1"));
    }
    if !(1..=100).contains(&per_page) {
        return Err(
            ApiError::validation("per_page harus 1..100.").field("per_page", "harus 1..100")
        );
    }
    Ok(Page {
        page,
        per_page,
        offset: (page - 1) * per_page,
    })
}

impl PhotoRow {
    pub fn into_item(self) -> PhotoItem {
        PhotoItem {
            url: format!("/api/v1/foto/{}/file", self.id),
            id: self.id,
            entitas: self.entitas,
            entitas_id: self.entitas_id,
            kategori: self.kategori,
            jenis_usaha: self.jenis_usaha,
            id_kredit: self.id_kredit,
            mime: self.mime,
            size_bytes: self.size_bytes,
            keterangan: self.keterangan,
            kesimpulan: self.kesimpulan,
            lokasi: self.lokasi,
            latitude: self.latitude,
            longitude: self.longitude,
            urutan: self.urutan,
            created_by: self.created_by,
            created_at: self.created_at,
        }
    }
}

impl FileKind {
    pub fn mime(self) -> &'static str {
        match self {
            FileKind::Jpeg => "image/jpeg",
            FileKind::Png => "image/png",
            FileKind::Pdf => "application/pdf",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            FileKind::Jpeg => "jpg",
            FileKind::Png => "png",
            FileKind::Pdf => "pdf",
        }
    }
}
