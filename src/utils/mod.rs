use chrono::{DateTime, Local, NaiveDate, NaiveTime, Utc};

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn today_str() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

pub fn format_kcal(kcal: f64) -> String {
    format!("{:.0}", kcal.round())
}

pub fn format_grams(g: f64) -> String {
    format!("{:.1}g", g)
}

pub fn format_inr(amount: f64) -> String {
    format!("₹{:.0}", amount.round())
}

pub fn clamp_non_negative(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn timestamp_to_local_hhmm(iso: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
}
