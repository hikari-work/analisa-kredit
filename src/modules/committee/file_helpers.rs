//! Uploaded-file kind sniffing, hashing, and safe naming.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Jpeg,
    Png,
    Pdf,
}

impl Kind {
    pub(super) fn mime(self) -> &'static str {
        match self {
            Kind::Jpeg => "image/jpeg",
            Kind::Png => "image/png",
            Kind::Pdf => "application/pdf",
        }
    }
    pub(super) fn ext(self) -> &'static str {
        match self {
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
            Kind::Pdf => "pdf",
        }
    }
}

pub(super) fn sniff(bytes: &[u8]) -> Option<Kind> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Kind::Jpeg)
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(Kind::Png)
    } else if bytes.starts_with(&[0x25, 0x50, 0x44, 0x46, 0x2D]) {
        Some(Kind::Pdf)
    } else {
        None
    }
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub(super) fn safe_file_name(raw: Option<&str>, ext: &str) -> ApiResult<String> {
    let Some(raw) = raw else {
        return Ok(format!("berkas.{ext}"));
    };
    let name = raw.trim();
    if name.is_empty() {
        return Ok(format!("berkas.{ext}"));
    }
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(
            ApiError::validation("Nama file tidak valid.").field("files", "nama file tidak valid")
        );
    }
    let truncated: String = name.chars().take(255).collect();
    if truncated.is_empty() {
        return Ok(format!("berkas.{ext}"));
    }
    Ok(truncated)
}

pub(super) fn content_disposition(name: &str) -> HeaderValue {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .filter(|c| *c != '"' && *c != '\\')
        .collect();
    HeaderValue::from_str(&format!("inline; filename=\"{safe}\""))
        .unwrap_or_else(|_| HeaderValue::from_static("inline"))
}
