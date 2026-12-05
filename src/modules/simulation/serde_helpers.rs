//! Serialization helpers.

use super::*;

pub fn f64v(d: Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}

pub fn format_money(d: Decimal) -> String {
    format!("{:.0}", d)
}

pub fn format_rate(d: Decimal) -> String {
    format!("{:.2}", d)
}

pub mod dec_ser {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::ToPrimitive;
    use serde::Serializer;

    pub fn serialize<S: Serializer>(d: &Decimal, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(d.to_f64().unwrap_or(0.0))
    }

    pub fn serialize_option<S: Serializer>(d: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
        match d.as_ref().and_then(|d| d.to_f64()) {
            Some(v) => s.serialize_some(&v),
            None => s.serialize_none(),
        }
    }
}
