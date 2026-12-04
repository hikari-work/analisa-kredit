//! Permohonan status machine, IDs, and scope checks.

use super::*;

pub(super) const STATUSES: [&str; 6] = [
    "DRAFT",
    "DIAJUKAN",
    "PERSETUJUAN_KOMITE",
    "REALISASI",
    "DITOLAK",
    "BATAL",
];

pub(super) fn valid_status(s: &str) -> bool {
    STATUSES.contains(&s)
}

pub(super) const PERCENT_MAX: Decimal = Decimal::from_parts(999_999, 0, 0, false, 4);

pub(super) fn money_ok(v: Decimal) -> bool {
    v >= Decimal::ZERO && v <= Decimal::from(crate::shared::money::MAX_MONEY)
}

pub(super) fn ensure_scope(user: &AuthUser, office_code: &str) -> ApiResult<()> {
    if user.can_see_office(office_code) {
        Ok(())
    } else {
        Err(ApiError::forbidden("Di luar scope kantor."))
    }
}

pub(super) fn jakarta_now() -> DateTime<FixedOffset> {
    let off = FixedOffset::east_opt(7 * 3600).expect("offset +07:00 valid");
    Utc::now().with_timezone(&off)
}

pub(super) fn new_id(office_code: &str, at: &DateTime<FixedOffset>) -> String {
    format!("{}{}", office_code, at.format("%Y%m%d%H%M%S"))
}

pub(super) fn is_legal_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("DIAJUKAN", "PERSETUJUAN_KOMITE")
            | ("DIAJUKAN", "DITOLAK")
            | ("PERSETUJUAN_KOMITE", "REALISASI")
            | ("DRAFT", "BATAL")
            | ("DIAJUKAN", "BATAL")
    )
}

pub(super) fn is_unique(e: &sqlx::Error) -> bool {
    matches!(e, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}
