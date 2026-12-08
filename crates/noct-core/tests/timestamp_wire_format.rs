//! Same expectations as `chrono_wire_format.rs`, through `noct_core::Timestamp` and its helpers.

use noct_core::Timestamp;
use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Out {
    created_at: Timestamp,
    published_at: Option<Timestamp>,
}

const BASE: i64 = 1_772_600_767; // 2026-03-04T05:06:07Z

fn at(nanos: u32) -> Timestamp {
    Timestamp::from_unix_nanos(BASE, nanos).unwrap()
}

fn ymdhms(y: i32, mo: u8, d: u8, h: u8, mi: u8, s: u8) -> Timestamp {
    let date = Date::from_calendar_date(y, Month::try_from(mo).unwrap(), d).unwrap();
    Timestamp::from(date.with_hms(h, mi, s).unwrap().assume_utc())
}

#[test]
fn json_serialization_uses_z_and_auto_subsecond_digits() {
    let cases = [
        (0, "2026-03-04T05:06:07Z"),
        (123_000_000, "2026-03-04T05:06:07.123Z"),
        (123_456_000, "2026-03-04T05:06:07.123456Z"),
        (120_000_000, "2026-03-04T05:06:07.120Z"),
        (100_000, "2026-03-04T05:06:07.000100Z"),
        (123_456_789, "2026-03-04T05:06:07.123456789Z"),
    ];
    for (nanos, expected) in cases {
        let json = serde_json::to_string(&Out { created_at: at(nanos), published_at: None }).unwrap();
        assert_eq!(json, format!("{{\"created_at\":\"{expected}\",\"published_at\":null}}"));
    }
    let json = serde_json::to_string(&Out { created_at: at(0), published_at: Some(at(5_000_000)) }).unwrap();
    assert_eq!(json, r#"{"created_at":"2026-03-04T05:06:07Z","published_at":"2026-03-04T05:06:07.005Z"}"#);
}

#[test]
fn json_deserialization_accepts_offsets_and_fractions() {
    let parse = |s: &str| -> Timestamp { serde_json::from_str(&format!("\"{s}\"")).unwrap() };
    assert_eq!(parse("2026-03-04T05:06:07Z"), at(0));
    assert_eq!(parse("2026-03-04T07:06:07+02:00"), at(0));
    assert_eq!(parse("2026-03-04T05:06:07.5Z"), at(500_000_000));
    assert_eq!(parse("2026-03-04T05:06:07.123456+00:00"), at(123_456_000));
    assert_eq!(parse("2026-03-04T03:36:07-01:30"), at(0));
    assert!(serde_json::from_str::<Timestamp>("\"2026-03-04\"").is_err());
    assert!(serde_json::from_str::<Timestamp>("\"2026-03-04 05:06:07\"").is_err());
    assert!(serde_json::from_str::<Timestamp>("\"nope\"").is_err());
    let none: Out = serde_json::from_str(r#"{"created_at":"2026-03-04T05:06:07Z","published_at":null}"#).unwrap();
    assert_eq!(none.published_at, None);
}

#[test]
fn audit_log_filter_parser() {
    let p = |v: &str| v.parse::<Timestamp>().ok();
    assert_eq!(p("2026-03-04T05:06:07Z"), Some(at(0)));
    assert_eq!(p("2026-03-04T07:06:07+02:00"), Some(at(0)));
    assert_eq!(p("2026-03-04T05:06:07.250Z"), Some(at(250_000_000)));
    assert_eq!(p("2026-03-04"), None);
    assert_eq!(p("2026-03-04T05:06:07"), None);
    assert_eq!(p("garbage"), None);
}

#[test]
fn to_rfc3339_uses_plus_zero_offset_and_auto_digits() {
    assert_eq!(at(0).to_rfc3339(), "2026-03-04T05:06:07+00:00");
    assert_eq!(at(123_000_000).to_rfc3339(), "2026-03-04T05:06:07.123+00:00");
    assert_eq!(at(123_456_000).to_rfc3339(), "2026-03-04T05:06:07.123456+00:00");
    assert_eq!(at(123_456_789).to_rfc3339(), "2026-03-04T05:06:07.123456789+00:00");
    assert_eq!((at(123_456_000) + Duration::days(30)).to_rfc3339(), "2026-04-03T05:06:07.123456+00:00");
    let back: Timestamp = "2026-03-04T05:06:07.123456+00:00".parse().unwrap();
    assert_eq!(back, at(123_456_000));
}

#[test]
fn formats() {
    let t = at(0);
    assert_eq!(t.format_dmy(), "04/03/2026");
    assert_eq!(t.format_ymd(), "2026-03-04");
    assert_eq!(t.format_compact(), "20260304T050607Z");
    assert_eq!(t.format_cli(), "2026-03-04 05:06:07 UTC");
    assert_eq!(at(123_000_000).format_cli(), "2026-03-04 05:06:07 UTC");
    let late = ymdhms(2027, 12, 31, 23, 59, 59);
    assert_eq!(late.format_dmy(), "31/12/2027");
    assert_eq!(late.format_compact(), "20271231T235959Z");
}

#[test]
fn discovery_stats_day_buckets() {
    let now = ymdhms(2026, 3, 1, 0, 0, 0);
    let today = now.date();
    let since = today - Duration::days(29);
    assert_eq!(since, Date::from_calendar_date(2026, Month::January, 31).unwrap());
    let days: Vec<Date> = (0..30).map(|i| since + Duration::days(i)).collect();
    assert_eq!(days.len(), 30);
    assert_eq!(noct_core::timestamp::format_date_ymd(days[0]), "2026-01-31");
    assert_eq!(days[29], today);
    let leap = ymdhms(2028, 3, 1, 0, 0, 0).date();
    assert_eq!(noct_core::timestamp::format_date_ymd(leap - Duration::days(29)), "2028-02-01");
    assert_eq!(noct_core::timestamp::format_date_ymd(leap - Duration::days(1)), "2028-02-29");
    let late = ymdhms(2026, 3, 1, 23, 59, 59);
    assert_eq!(late.date(), today);
    assert_eq!(late.date().weekday().number_days_from_monday(), 6);
}

#[test]
fn iso_week_bounds() {
    // Sunday 23:59:59 -> Monday of the same week; Monday 00:00 -> itself.
    let sun = ymdhms(2026, 3, 1, 23, 59, 59);
    assert_eq!(sun.iso_week_start(), ymdhms(2026, 2, 23, 0, 0, 0));
    assert_eq!(sun.iso_week_label(), "2026w09");
    let mon = ymdhms(2026, 3, 2, 0, 0, 0);
    assert_eq!(mon.iso_week_start(), mon);
    assert_eq!(mon.iso_week_label(), "2026w10");
    // Year change: 2027-01-01 is a Friday of ISO week 53 of 2026.
    let ny = ymdhms(2027, 1, 1, 12, 0, 0);
    assert_eq!(ny.iso_week_start(), ymdhms(2026, 12, 28, 0, 0, 0));
    assert_eq!(ny.iso_week_label(), "2026w53");
    // Leap day.
    assert_eq!(ymdhms(2028, 2, 29, 10, 0, 0).iso_week_start(), ymdhms(2028, 2, 28, 0, 0, 0));
}

#[test]
fn unix_timestamp_round_trip() {
    assert_eq!(at(0).unix(), BASE);
    assert_eq!(Timestamp::from_unix(BASE), Some(at(0)));
    assert_eq!(at(123_456_000).subsec_micros(), 123_456);
}

#[test]
fn parse_accepts_space_separator_like_chrono() {
    let t: noct_core::Timestamp = "2026-03-04 05:06:07+02:00".parse().unwrap();
    assert_eq!(t.to_rfc3339(), "2026-03-04T03:06:07+00:00");
}

#[test]
fn trunc_subsecs_drops_fraction() {
    let t: noct_core::Timestamp = "2026-03-04T05:06:07.123456Z".parse().unwrap();
    assert_eq!(t.trunc_subsecs().to_rfc3339(), "2026-03-04T05:06:07+00:00");
}
