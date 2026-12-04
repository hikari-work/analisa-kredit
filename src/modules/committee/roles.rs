//! Role matrix, divisi/keputusan labels, and office visibility.

use super::*;

pub(super) fn f64v(d: Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}

pub(super) fn parse_body<T: DeserializeOwned>(body: Value) -> ApiResult<T> {
    serde_json::from_value(body).map_err(|e| ApiError::validation(format!("Body tidak valid: {e}")))
}

pub(super) fn role_can_write_division(role: &str, division: i16) -> bool {
    match division {
        1 => matches!(
            role,
            "AO" | "KOMITE"
                | "KEPALA_CABANG"
                | "KEPALA_WILAYAH"
                | "DIREKTUR_BISNIS"
                | "DIREKTUR_UTAMA"
        ),
        2 => role == "ANALIS",
        3 => role == "KOMITE",
        4 => matches!(role, "KOMITE" | "ADMIN"),
        _ => false,
    }
}

pub(super) fn role_for_authority(authority: i16) -> Option<&'static str> {
    match authority {
        10 => Some("KEPALA_CABANG"),
        20 => Some("KEPALA_WILAYAH"),
        40 => Some("DIREKTUR_BISNIS"),
        50 => Some("DIREKTUR_UTAMA"),
        _ => None,
    }
}

pub(super) fn can_decide(role: &str, authority: i16) -> bool {
    role == "ADMIN" || role_for_authority(authority) == Some(role)
}

pub(super) fn division_label(division: i16) -> &'static str {
    match division {
        1 => "BISNIS",
        2 => "ANALIS",
        3 => "RISIKO",
        4 => "LEGAL",
        9 => "PEMUTUS",
        _ => "LAINNYA",
    }
}

pub(super) fn decision_label(decision: i16) -> &'static str {
    match decision {
        1 => "Merekomendasikan",
        2 => "Tidak Merekomendasikan",
        3 => "Menyetujui",
        4 => "Tidak Menyetujui",
        _ => "",
    }
}

pub(super) fn role_label(role: &str) -> &'static str {
    match role {
        "AO" => "Account Officer",
        "ANALIS" => "Wakakas/Wakasi",
        "KOMITE" => "Komite",
        "KEPALA_CABANG" => "Kacab/Kabag",
        "KEPALA_WILAYAH" => "Kepala Wilayah / Divisi",
        "DIREKTUR_BISNIS" => "Direktur Bisnis",
        "DIREKTUR_UTAMA" => "Direktur Utama",
        "ADMIN" => "Administrator",
        "AUDITOR" => "Auditor",
        _ => "",
    }
}

pub(super) fn sees_all(user: &AuthUser) -> bool {
    user.role == "KOMITE" || user.can_see_office("")
}

pub(super) fn can_see(user: &AuthUser, code: &str) -> bool {
    sees_all(user) || code == user.kode_kantor
}

pub(super) fn quality_code(quality: &str) -> i32 {
    match quality {
        "LANCAR" => 1,
        "DPK" => 2,
        "KURANG_LANCAR" => 3,
        "DIRAGUKAN" => 4,
        "MACET" => 5,
        _ => 0,
    }
}

pub(super) fn position_of(role: &str) -> Option<&'static str> {
    let label = role_label(role);
    if label.is_empty() { None } else { Some(label) }
}
