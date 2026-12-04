//! Request body parsing primitives.

use super::*;

pub(super) fn bad(field: &str, msg: &str) -> ApiError {
    ApiError::validation(format!("{field} {msg}.")).field(field, msg)
}

pub(super) fn optional(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(super) fn dec<S: Serializer>(v: &Decimal, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64(v.to_f64().unwrap_or(0.0))
}

pub(super) fn dec_opt<S: Serializer>(v: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
    match v.as_ref().and_then(|d| d.to_f64()) {
        Some(f) => s.serialize_some(&f),
        None => s.serialize_none(),
    }
}

pub(super) fn req_text(v: &Value, field: &str) -> ApiResult<String> {
    match v {
        Value::String(s) => {
            let s = s.trim().to_string();
            if s.is_empty() {
                Err(bad(field, "wajib diisi"))
            } else {
                Ok(s)
            }
        }
        _ => Err(bad(field, "harus berupa teks")),
    }
}

pub(super) fn opt_text(v: &Value, field: &str) -> ApiResult<Option<String>> {
    if v.is_null() {
        return Ok(None);
    }
    req_text(v, field).map(Some)
}

pub(super) fn small(v: &Value, field: &str) -> ApiResult<i16> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .filter(|n| *n >= i16::MIN as i64 && *n <= i16::MAX as i64)
            .map(|n| n as i16)
            .ok_or_else(|| bad(field, "harus bilangan bulat")),
        _ => Err(bad(field, "harus bilangan bulat")),
    }
}

pub(super) fn opt_small(v: &Value, field: &str) -> ApiResult<Option<i16>> {
    if v.is_null() {
        return Ok(None);
    }
    small(v, field).map(Some)
}

pub(super) fn money(v: &Value, field: &str) -> ApiResult<Decimal> {
    match v {
        Value::Number(n) => {
            Decimal::from_str(&n.to_string()).map_err(|_| bad(field, "harus berupa angka"))
        }
        _ => Err(bad(field, "harus berupa angka")),
    }
}

pub(super) fn opt_money(v: &Value, field: &str) -> ApiResult<Option<Decimal>> {
    if v.is_null() {
        return Ok(None);
    }
    money(v, field).map(Some)
}

pub(super) fn date_of(v: &Value, field: &str) -> ApiResult<NaiveDate> {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        _ => return Err(bad(field, "harus YYYY-MM-DD")),
    };
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").map_err(|_| bad(field, "harus YYYY-MM-DD"))
}

pub(super) fn opt_date(v: &Value, field: &str) -> ApiResult<Option<NaiveDate>> {
    if v.is_null() {
        return Ok(None);
    }
    match v {
        Value::String(s) if s.trim().is_empty() => Ok(None),
        _ => date_of(v, field).map(Some),
    }
}

pub(super) fn take<'a>(
    m: &'a Map<String, Value>,
    partial: bool,
    field: &str,
) -> ApiResult<Option<&'a Value>> {
    match m.get(field) {
        Some(v) => Ok(Some(v)),
        None if partial => Ok(None),
        None => Err(bad(field, "wajib diisi")),
    }
}
