//! UTC timestamps used in the database, cache and command output.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

/// A UTC instant with nanosecond precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    seconds: i64,
    nanos: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseTimestampError;

impl fmt::Display for ParseTimestampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid RFC 3339 timestamp")
    }
}

impl std::error::Error for ParseTimestampError {}

// Gregorian calendar conversions, with day zero at the Unix epoch.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + i64::from(month <= 2), month, day)
}

impl Timestamp {
    pub fn now() -> Self {
        SystemTime::now().into()
    }

    pub fn from_unix_seconds(seconds: i64) -> Self {
        Self { seconds, nanos: 0 }
    }

    pub fn timestamp(self) -> i64 {
        self.seconds
    }

    /// Whole elapsed seconds, including negative values for future timestamps.
    pub fn seconds_since(self, earlier: Self) -> i64 {
        let nanos = (i128::from(self.seconds) - i128::from(earlier.seconds)) * 1_000_000_000
            + i128::from(self.nanos)
            - i128::from(earlier.nanos);
        (nanos / 1_000_000_000).clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }

    pub fn parse(value: &str) -> Result<Self, ParseTimestampError> {
        value.parse()
    }

    fn rfc3339(self, utc_suffix: &str) -> String {
        let (year, month, day) = civil_from_days(self.seconds.div_euclid(86400));
        let time = self.seconds.rem_euclid(86400);
        let fraction = if self.nanos == 0 {
            String::new()
        } else if self.nanos.is_multiple_of(1_000_000) {
            format!(".{:03}", self.nanos / 1_000_000)
        } else if self.nanos.is_multiple_of(1_000) {
            format!(".{:06}", self.nanos / 1_000)
        } else {
            format!(".{:09}", self.nanos)
        };
        format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{fraction}{utc_suffix}",
            time / 3600,
            time / 60 % 60,
            time % 60
        )
    }

    pub fn to_rfc3339(self) -> String {
        self.rfc3339("+00:00")
    }

    /// Format the date using the tokens needed by the CLI and HTTP headers.
    pub fn format(self, pattern: &str) -> String {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let days = self.seconds.div_euclid(86400);
        let (year, month, day) = civil_from_days(days);
        let time = self.seconds.rem_euclid(86400);
        let mut result = String::new();
        let mut chars = pattern.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                result.push(c);
                continue;
            }
            match chars.next() {
                Some('Y') => result.push_str(&format!("{year:04}")),
                Some('m') => result.push_str(&format!("{month:02}")),
                Some('d') => result.push_str(&format!("{day:02}")),
                Some('H') => result.push_str(&format!("{:02}", time / 3600)),
                Some('M') => result.push_str(&format!("{:02}", time / 60 % 60)),
                Some('S') => result.push_str(&format!("{:02}", time % 60)),
                Some('b') => result.push_str(MONTHS[(month - 1) as usize]),
                Some('a') => result.push_str(DAYS[(days + 4).rem_euclid(7) as usize]),
                Some('%') => result.push('%'),
                Some(other) => {
                    result.push('%');
                    result.push(other);
                }
                None => result.push('%'),
            }
        }
        result
    }
}

impl From<SystemTime> for Timestamp {
    fn from(value: SystemTime) -> Self {
        match value.duration_since(UNIX_EPOCH) {
            Ok(d) => Self {
                seconds: i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
                nanos: d.subsec_nanos(),
            },
            Err(e) => {
                let d = e.duration();
                let seconds = i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
                if d.subsec_nanos() == 0 {
                    Self {
                        seconds: -seconds,
                        nanos: 0,
                    }
                } else {
                    Self {
                        seconds: -seconds - 1,
                        nanos: 1_000_000_000 - d.subsec_nanos(),
                    }
                }
            }
        }
    }
}

impl FromStr for Timestamp {
    type Err = ParseTimestampError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let invalid = ParseTimestampError;
        if !value.is_ascii() || value.len() < 20 {
            return Err(invalid);
        }
        let b = value.as_bytes();
        let number = |start: usize, end: usize| -> Result<i64, ParseTimestampError> {
            let part = b.get(start..end).ok_or(invalid)?;
            if !part.iter().all(u8::is_ascii_digit) {
                return Err(invalid);
            }
            Ok(part.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0')))
        };
        if b[4] != b'-'
            || b[7] != b'-'
            || !matches!(b[10], b'T' | b't' | b' ')
            || b[13] != b':'
            || b[16] != b':'
        {
            return Err(invalid);
        }
        let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
        let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
        if year == 0
            || !(1..=12).contains(&month)
            || !(1..=31).contains(&day)
            || hour > 23
            || minute > 59
            || second > 59
        {
            return Err(invalid);
        }
        let days = days_from_civil(year, month, day);
        if civil_from_days(days) != (year, month, day) {
            return Err(invalid);
        }
        let mut pos = 19;
        let mut nanos = 0;
        if b.get(pos) == Some(&b'.') {
            pos += 1;
            let start = pos;
            while b.get(pos).is_some_and(u8::is_ascii_digit) {
                if pos - start < 9 {
                    nanos = nanos * 10 + u32::from(b[pos] - b'0');
                }
                pos += 1;
            }
            if pos == start {
                return Err(invalid);
            }
            for _ in (pos - start).min(9)..9 {
                nanos *= 10;
            }
        }
        let offset = match b.get(pos) {
            Some(b'Z' | b'z') if pos + 1 == b.len() => 0,
            Some(b' ') if &b[pos..] == b" UTC" => 0,
            Some(sign @ (b'+' | b'-')) if pos + 6 == b.len() && b[pos + 3] == b':' => {
                let (h, m) = (number(pos + 1, pos + 3)?, number(pos + 4, pos + 6)?);
                if h > 23 || m > 59 {
                    return Err(invalid);
                }
                (h * 3600 + m * 60) * if *sign == b'+' { 1 } else { -1 }
            }
            _ => return Err(invalid),
        };
        Ok(Self {
            seconds: days * 86400 + hour * 3600 + minute * 60 + second - offset,
            nanos,
        })
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.rfc3339("Z"))
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_offsets_and_fractional_seconds() {
        let ts: Timestamp = "2024-02-29T01:30:00.123456789+01:30".parse().unwrap();
        assert_eq!(ts.to_rfc3339(), "2024-02-29T00:00:00.123456789+00:00");
        assert_eq!(
            serde_json::to_string(&ts).unwrap(),
            "\"2024-02-29T00:00:00.123456789Z\""
        );
        assert_eq!(
            serde_json::from_str::<Timestamp>("\"2024-02-29T00:00:00.123456789Z\"").unwrap(),
            ts
        );
    }

    #[test]
    fn validates_dates_and_formats_http_dates() {
        assert_eq!(
            Timestamp::parse("2024-01-15 10:30:00 UTC")
                .unwrap()
                .to_rfc3339(),
            "2024-01-15T10:30:00+00:00"
        );
        for invalid in [
            "2023-02-29T00:00:00Z",
            "2024-13-01T00:00:00Z",
            "2024-01-01T25:00:00Z",
            "2024-01-01T00:00:00+24:00",
        ] {
            assert!(invalid.parse::<Timestamp>().is_err());
        }
        assert_eq!(
            Timestamp::from_unix_seconds(-1).format("%a, %d %b %Y %H:%M:%S GMT"),
            "Wed, 31 Dec 1969 23:59:59 GMT"
        );
        assert_eq!(
            Timestamp::from_unix_seconds(0).to_rfc3339(),
            "1970-01-01T00:00:00+00:00"
        );
    }
}
