//! Legacy wire codes <-> DB enum labels.

pub(super) const KIND: [(&str, &str); 4] = [
    ("1", "USAHA_GT_100JT"),
    ("2", "POTONG_GAJI"),
    ("3", "BACK_TO_BACK"),
    ("4", "USAHA_LTE_100JT"),
];

pub(super) const PERIOD: [(&str, &str); 1] = [("1", "LAPORAN_KEUANGAN_TERBARU")];

pub(super) fn kind_label(input: &str) -> Option<&'static str> {
    let s = input.trim();
    KIND.iter()
        .find(|(k, l)| *k == s || l.eq_ignore_ascii_case(s))
        .map(|(_, l)| *l)
}

pub(super) fn kind_code(label: &str) -> Option<&'static str> {
    KIND.iter().find(|(_, l)| *l == label).map(|(k, _)| *k)
}

pub(super) fn period_label(input: &str) -> Option<&'static str> {
    let s = input.trim();
    PERIOD
        .iter()
        .find(|(k, l)| *k == s || l.eq_ignore_ascii_case(s))
        .map(|(_, l)| *l)
}

pub(super) fn period_code(label: &str) -> Option<&'static str> {
    PERIOD.iter().find(|(_, l)| *l == label).map(|(k, _)| *k)
}
