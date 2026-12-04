//! Decimal helpers and the `dec_ser` serde shim.

use super::*;

pub(super) fn dec_value(v: &Value) -> Option<Decimal> {
    match v {
        Value::Number(n) => n.to_string().parse().ok(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub(super) fn detail_dec(d: &Map<String, Value>, key: &str) -> Option<Decimal> {
    d.get(key).and_then(dec_value)
}

pub(super) fn f64v(d: Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}

pub(super) fn field_err(name: &str, msg: impl Into<String>) -> ApiError {
    let msg = msg.into();
    ApiError::validation(format!("{name}: {msg}")).field(name, msg)
}

pub(super) mod dec_ser {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::ToPrimitive;
    use serde::Serializer;

    pub fn serialize<S: Serializer>(d: &Decimal, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(d.to_f64().unwrap_or(0.0))
    }

    pub fn serialize_option<S: Serializer>(d: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(v) => s.serialize_f64(v.to_f64().unwrap_or(0.0)),
            None => s.serialize_none(),
        }
    }
}
