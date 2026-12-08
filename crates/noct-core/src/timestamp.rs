//! `Timestamp`: a UTC instant with the exact wire format that `chrono::DateTime<Utc>` had.
//!
//! JSON uses RFC 3339 with `Z` and 0, 3, 6 or 9 sub-second digits (chrono `SecondsFormat::AutoSi`).
//! `to_rfc3339()` uses `+00:00` instead of `Z`, like chrono. One place defines the format, so a
//! forgotten `#[serde(with = ...)]` cannot change the API silently.

use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgHasArrayType, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, Postgres, Type};
use time::format_description::well_known::Rfc3339;
use time::{Date, Duration, OffsetDateTime, UtcOffset};

/// Error returned when a string is not a valid RFC 3339 date-time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampParseError(String);

impl fmt::Display for TimestampParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid RFC 3339 timestamp: {}", self.0)
    }
}

impl std::error::Error for TimestampParseError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(OffsetDateTime);

impl Timestamp {
    pub const UNIX_EPOCH: Timestamp = Timestamp(OffsetDateTime::UNIX_EPOCH);

    pub fn now() -> Self {
        Self(OffsetDateTime::now_utc())
    }

    /// From unix seconds. `None` when out of range.
    pub fn from_unix(secs: i64) -> Option<Self> {
        OffsetDateTime::from_unix_timestamp(secs).ok().map(Self)
    }

    /// From unix seconds and nanoseconds (`nanos` < 1_000_000_000). `None` when out of range.
    pub fn from_unix_nanos(secs: i64, nanos: u32) -> Option<Self> {
        let base = OffsetDateTime::from_unix_timestamp(secs).ok()?;
        if nanos >= 1_000_000_000 {
            return None;
        }
        base.replace_nanosecond(nanos).ok().map(Self)
    }

    /// Unix seconds (chrono `timestamp()`).
    pub fn unix(&self) -> i64 {
        self.0.unix_timestamp()
    }

    /// Sub-second part in microseconds (chrono `timestamp_subsec_micros()`).
    pub fn subsec_micros(&self) -> u32 {
        self.0.microsecond()
    }

    /// Drops the sub-second part (chrono `trunc_subsecs(0)`).
    pub fn trunc_subsecs(self) -> Self {
        Self(self.0.replace_nanosecond(0).expect("0 ns is always valid"))
    }

    /// Unix microseconds (chrono `timestamp_micros()`).
    pub fn unix_micros(&self) -> i64 {
        self.unix() * 1_000_000 + i64::from(self.subsec_micros())
    }

    /// Sub-second part in nanoseconds.
    pub fn subsec_nanos(&self) -> u32 {
        self.0.nanosecond()
    }

    pub fn inner(&self) -> OffsetDateTime {
        self.0
    }

    /// UTC calendar day (chrono `date_naive()`).
    pub fn date(&self) -> Date {
        self.0.date()
    }

    /// `dd/mm/yyyy` (profiles cooldown, newsletter).
    pub fn format_dmy(&self) -> String {
        let d = self.0.date();
        format!("{:02}/{:02}/{:04}", d.day(), u8::from(d.month()), d.year())
    }

    /// `yyyy-mm-dd` (legal documents).
    pub fn format_ymd(&self) -> String {
        format_date_ymd(self.0.date())
    }

    /// `yyyymmddThhmmssZ` (backup dump key).
    pub fn format_compact(&self) -> String {
        let (d, t) = (self.0.date(), self.0.time());
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            d.year(),
            u8::from(d.month()),
            d.day(),
            t.hour(),
            t.minute(),
            t.second()
        )
    }

    /// `yyyy-mm-dd hh:mm:ss UTC`, no sub-second digits (noct-ctl output).
    pub fn format_cli(&self) -> String {
        let t = self.0.time();
        format!("{} {:02}:{:02}:{:02} UTC", self.format_ymd(), t.hour(), t.minute(), t.second())
    }

    /// RFC 3339 with `+00:00` and 0/3/6/9 sub-second digits (chrono `to_rfc3339()`).
    pub fn to_rfc3339(&self) -> String {
        self.rfc3339_with("+00:00")
    }

    /// Midnight UTC of the Monday of the ISO week that contains this instant.
    pub fn iso_week_start(&self) -> Self {
        let date = self.0.date();
        let monday = date - Duration::days(i64::from(date.weekday().number_days_from_monday()));
        Self(monday.midnight().assume_utc())
    }

    /// ISO week label `YYYYwWW` (for example `2026w10`).
    pub fn iso_week_label(&self) -> String {
        let (year, week, _) = self.0.date().to_iso_week_date();
        format!("{year}w{week:02}")
    }

    fn rfc3339_with(&self, zone: &str) -> String {
        let (d, t) = (self.0.date(), self.0.time());
        let mut out = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            d.year(),
            u8::from(d.month()),
            d.day(),
            t.hour(),
            t.minute(),
            t.second()
        );
        let n = t.nanosecond();
        if n != 0 {
            if n % 1_000_000 == 0 {
                out.push_str(&format!(".{:03}", n / 1_000_000));
            } else if n % 1_000 == 0 {
                out.push_str(&format!(".{:06}", n / 1_000));
            } else {
                out.push_str(&format!(".{n:09}"));
            }
        }
        out.push_str(zone);
        out
    }
}

/// `yyyy-mm-dd` of a `time::Date` (same as chrono `NaiveDate` Display for years 0000-9999).
pub fn format_date_ymd(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // chrono prints the same as Display for DateTime<Utc>'s Debug: `2026-03-04T05:06:07Z`.
        f.write_str(&self.rfc3339_with("Z"))
    }
}

/// Same as chrono `Display` for `DateTime<Utc>`: `2026-03-04 05:06:07 UTC` (plus `.fff` digits when present).
impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.rfc3339_with("");
        f.write_str(&s.replacen('T', " ", 1))?;
        f.write_str(" UTC")
    }
}

impl FromStr for Timestamp {
    type Err = TimestampParseError;

    /// RFC 3339 with any offset, converted to UTC.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // chrono also accepted a space as the date/time separator; keep that for
        // compatibility with existing clients.
        let normalized;
        let input = if s.as_bytes().get(10) == Some(&b' ') {
            normalized = format!("{}T{}", &s[..10], &s[11..]);
            normalized.as_str()
        } else {
            s
        };
        OffsetDateTime::parse(input, &Rfc3339)
            .map(|d| Self(d.to_offset(UtcOffset::UTC)))
            .map_err(|_| TimestampParseError(s.to_owned()))
    }
}

impl From<OffsetDateTime> for Timestamp {
    fn from(d: OffsetDateTime) -> Self {
        Self(d.to_offset(UtcOffset::UTC))
    }
}

impl From<Timestamp> for OffsetDateTime {
    fn from(t: Timestamp) -> Self {
        t.0
    }
}

impl Add<Duration> for Timestamp {
    type Output = Timestamp;
    fn add(self, rhs: Duration) -> Timestamp {
        Timestamp(self.0 + rhs)
    }
}

impl Sub<Duration> for Timestamp {
    type Output = Timestamp;
    fn sub(self, rhs: Duration) -> Timestamp {
        Timestamp(self.0 - rhs)
    }
}

impl Sub<Timestamp> for Timestamp {
    type Output = Duration;
    fn sub(self, rhs: Timestamp) -> Duration {
        self.0 - rhs.0
    }
}

impl AddAssign<Duration> for Timestamp {
    fn add_assign(&mut self, rhs: Duration) {
        self.0 += rhs;
    }
}

impl SubAssign<Duration> for Timestamp {
    fn sub_assign(&mut self, rhs: Duration) {
        self.0 -= rhs;
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.rfc3339_with("Z"))
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Timestamp;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an RFC 3339 date-time string")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Timestamp, E> {
                v.parse().map_err(E::custom)
            }
        }
        d.deserialize_str(V)
    }
}

impl Type<Postgres> for Timestamp {
    fn type_info() -> PgTypeInfo {
        <OffsetDateTime as Type<Postgres>>::type_info()
    }
    fn compatible(ty: &PgTypeInfo) -> bool {
        <OffsetDateTime as Type<Postgres>>::compatible(ty)
    }
}

impl PgHasArrayType for Timestamp {
    fn array_type_info() -> PgTypeInfo {
        <OffsetDateTime as PgHasArrayType>::array_type_info()
    }
    fn array_compatible(ty: &PgTypeInfo) -> bool {
        <OffsetDateTime as PgHasArrayType>::array_compatible(ty)
    }
}

impl Encode<'_, Postgres> for Timestamp {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <OffsetDateTime as Encode<Postgres>>::encode_by_ref(&self.0, buf)
    }
    fn size_hint(&self) -> usize {
        <OffsetDateTime as Encode<Postgres>>::size_hint(&self.0)
    }
}

impl Decode<'_, Postgres> for Timestamp {
    fn decode(value: PgValueRef<'_>) -> Result<Self, BoxDynError> {
        Ok(Timestamp::from(<OffsetDateTime as Decode<Postgres>>::decode(value)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(nanos: u32) -> Timestamp {
        Timestamp::from_unix_nanos(1_772_600_767, nanos).unwrap()
    }

    #[test]
    fn unix_micros_matches_chrono_semantics() {
        assert_eq!(at(123_456_789).unix_micros(), 1_772_600_767_123_456);
        assert_eq!(Timestamp::from_unix_nanos(-1, 500_000_000).unwrap().unix_micros(), -500_000);
    }

    #[test]
    fn serde_round_trip_keeps_value() {
        for n in [0, 5_000_000, 123_456_000, 123_456_789] {
            let json = serde_json::to_string(&at(n)).unwrap();
            assert_eq!(serde_json::from_str::<Timestamp>(&json).unwrap(), at(n));
        }
    }

    #[test]
    fn display_matches_chrono() {
        assert_eq!(at(0).to_string(), "2026-03-04 05:06:07 UTC");
        assert_eq!(at(123_000_000).to_string(), "2026-03-04 05:06:07.123 UTC");
        assert_eq!(format!("{:?}", at(0)), "2026-03-04T05:06:07Z");
    }

    #[test]
    fn arithmetic() {
        assert_eq!((at(0) + Duration::days(30)).to_rfc3339(), "2026-04-03T05:06:07+00:00");
        assert_eq!(at(0) + Duration::hours(1) - at(0), Duration::hours(1));
        assert!(at(0) < at(1));
    }

    #[test]
    fn rejects_non_rfc3339() {
        for bad in ["2026-03-04", "2026-03-04T05:06:07", "garbage", ""] {
            assert!(bad.parse::<Timestamp>().is_err(), "{bad}");
        }
    }
}
