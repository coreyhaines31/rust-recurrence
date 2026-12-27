//! Calendar math for local (floating) dates and times in the proleptic Gregorian calendar.

use std::fmt;

/// The earliest year the library accepts.
pub const MIN_YEAR: i64 = 1;

/// The latest year the library accepts. Expansion stops after this year.
pub const MAX_YEAR: i64 = 9999;

/// What went wrong, so callers can react without reading the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The rule, date, or option is malformed or breaks an RFC 5545 rule.
    Invalid,
    /// The input is valid RFC 5545 (or a known extension) that v1 does not implement.
    Unsupported,
    /// Nothing bounds the rule: no COUNT, no UNTIL, no maximum count and no end date.
    MissingLimit,
    /// The expansion would return more than [`MAX_OCCURRENCES`](crate::MAX_OCCURRENCES) values.
    TooMany,
    /// The expansion scanned more periods than its scan limit allows.
    ScanLimit,
}

impl ErrorKind {
    /// The lowercase name of an error kind, as the CLI prints it.
    pub fn name(self) -> &'static str {
        match self {
            ErrorKind::Invalid => "invalid",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::MissingLimit => "missing_limit",
            ErrorKind::TooMany => "too_many",
            ErrorKind::ScanLimit => "scan_limit",
        }
    }
}

/// The one failure type of this library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Error {
            kind,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Error::new(ErrorKind::Invalid, message)
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Error::new(ErrorKind::Unsupported, message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// True when `year` has a February 29.
pub fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The number of days in `month` (1 to 12) of `year`.
pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// 365, or 366 in a leap year.
pub fn days_in_year(year: i64) -> i64 {
    if is_leap_year(year) {
        366
    } else {
        365
    }
}

/// A day number that grows by one each day: 0 is 0000-03-01, so every supported date is positive.
pub fn day_number(year: i64, month: i64, day: i64) -> i64 {
    // Count years from March so the leap day is the last day of the year.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let march_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * march_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era
}

/// The date of a day number from [`day_number`], with no time of day.
pub fn date_of_day_number(n: i64) -> DateTime {
    let era = n / 146_097;
    let day_of_era = n - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    DateTime::date(year, month, day)
}

/// The weekday of a day number: 0 is Monday and 6 is Sunday.
pub fn weekday_of_day_number(n: i64) -> i64 {
    (n + 2) % 7
}

/// The weekday of a date: 0 is Monday and 6 is Sunday.
pub fn weekday(year: i64, month: i64, day: i64) -> i64 {
    weekday_of_day_number(day_number(year, month, day))
}

/// The day of the year, 1 for January 1.
pub fn day_of_year(year: i64, month: i64, day: i64) -> i64 {
    day_number(year, month, day) - day_number(year, 1, 1) + 1
}

/// A local date or date-time with no time zone, as RFC 5545 calls "floating" time.
///
/// `Display` prints ISO 8601 extended text (`2026-01-06` or `2026-01-06T09:30:00`);
/// [`DateTime::format_basic`] prints RFC 5545 basic text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    /// False for a DATE value (no time of day), true for a DATE-TIME value.
    pub has_time: bool,
}

impl DateTime {
    /// A DATE value: a day with no time of day.
    pub fn date(year: i64, month: i64, day: i64) -> Self {
        DateTime {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
            has_time: false,
        }
    }

    /// A DATE-TIME value.
    pub fn new(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Self {
        DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            has_time: true,
        }
    }

    /// The day number of this value's date (see [`day_number`]).
    pub fn days(&self) -> i64 {
        day_number(self.year, self.month, self.day)
    }

    /// A number that orders values by date and time: seconds since 0000-03-01 00:00:00.
    pub fn key(&self) -> i64 {
        self.days() * 86_400 + self.hour * 3600 + self.minute * 60 + self.second
    }

    /// The value at `key` seconds (see [`DateTime::key`]), as a date-time.
    pub fn from_key(key: i64) -> Self {
        let date = date_of_day_number(key / 86_400);
        let s = key % 86_400;
        DateTime::new(
            date.year,
            date.month,
            date.day,
            s / 3600,
            s % 3600 / 60,
            s % 60,
        )
    }

    /// The weekday of this value: 0 is Monday and 6 is Sunday.
    pub fn weekday(&self) -> i64 {
        weekday_of_day_number(self.days())
    }

    /// RFC 5545 basic text: `20260106` for a date, `20260106T093000` for a date-time.
    pub fn format_basic(&self) -> String {
        let mut s = format!("{:04}{:02}{:02}", self.year, self.month, self.day);
        if self.has_time {
            s.push_str(&format!(
                "T{:02}{:02}{:02}",
                self.hour, self.minute, self.second
            ));
        }
        s
    }

    /// Checks that the fields name a real date and time in a supported year. `what` names
    /// the value in the error message, such as `start`.
    pub fn validate(&self, what: &str) -> Result<(), Error> {
        if self.year < MIN_YEAR || self.year > MAX_YEAR {
            return Err(Error::invalid(format!(
                "{what}: year {} is outside {MIN_YEAR} to {MAX_YEAR}",
                self.year
            )));
        }
        if self.month < 1 || self.month > 12 {
            return Err(Error::invalid(format!(
                "{what}: month {} is not 1 to 12",
                self.month
            )));
        }
        let dim = days_in_month(self.year, self.month);
        if self.day < 1 || self.day > dim {
            return Err(Error::invalid(format!(
                "{what}: {self} is not a real date (day {} of a {dim}-day month)",
                self.day
            )));
        }
        if self.hour < 0 || self.hour > 23 {
            return Err(Error::invalid(format!(
                "{what}: hour {} is not 0 to 23",
                self.hour
            )));
        }
        if self.minute < 0 || self.minute > 59 {
            return Err(Error::invalid(format!(
                "{what}: minute {} is not 0 to 59",
                self.minute
            )));
        }
        if self.second == 60 {
            return Err(Error::unsupported(format!(
                "{what}: leap seconds (second 60) are not supported"
            )));
        }
        if self.second < 0 || self.second > 59 {
            return Err(Error::invalid(format!(
                "{what}: second {} is not 0 to 59",
                self.second
            )));
        }
        Ok(())
    }
}

impl fmt::Display for DateTime {
    /// ISO 8601 extended text: `2026-01-06` for a date, `2026-01-06T09:30:00` for a date-time.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)?;
        if self.has_time {
            write!(f, "T{:02}:{:02}:{:02}", self.hour, self.minute, self.second)?;
        }
        Ok(())
    }
}

/// The result of [`parse_date_time`]: the value and whether it ended in `Z` (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parsed {
    pub value: DateTime,
    pub utc: bool,
}

/// Reads `count` ASCII digits of `s` from byte `from`.
fn digits_at(s: &str, from: usize, count: usize, what: &str) -> Result<i64, Error> {
    let Some(bytes) = s.as_bytes().get(from..from + count) else {
        return Err(Error::invalid(format!("{what}: \"{s}\" is too short")));
    };
    bytes.iter().try_fold(0i64, |v, &c| {
        if c.is_ascii_digit() {
            Ok(v * 10 + i64::from(c - b'0'))
        } else {
            Err(Error::invalid(format!(
                "{what}: \"{s}\" has a non-digit where a digit belongs"
            )))
        }
    })
}

/// Parses `2026-01-06`, `20260106`, `2026-01-06T09:30:00`, `2026-01-06T09:30`, or
/// `20260106T093000`, with an optional trailing `Z`. A lowercase `t` or `z` also works.
/// `what` names the value in error messages, such as `start` or `UNTIL`.
pub fn parse_date_time(text: &str, what: &str) -> Result<Parsed, Error> {
    let s = text.trim().to_ascii_uppercase();
    if s.is_empty() {
        return Err(Error::invalid(format!("{what}: empty date")));
    }
    let (body, utc) = match s.strip_suffix('Z') {
        Some(body) => (body, true),
        None => (s.as_str(), false),
    };
    let (date_part, time_part) = match body.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (body, None),
    };

    let db = date_part.as_bytes();
    let (year, month, day) = if db.len() == 10 && db[4] == b'-' && db[7] == b'-' {
        (
            digits_at(date_part, 0, 4, what)?,
            digits_at(date_part, 5, 2, what)?,
            digits_at(date_part, 8, 2, what)?,
        )
    } else if db.len() == 8 {
        (
            digits_at(date_part, 0, 4, what)?,
            digits_at(date_part, 4, 2, what)?,
            digits_at(date_part, 6, 2, what)?,
        )
    } else {
        return Err(Error::invalid(format!(
            "{what}: \"{text}\" is not a date like 2026-01-06 or 20260106"
        )));
    };

    let value = match time_part {
        Some(t) => {
            let tb = t.as_bytes();
            let (hour, minute, second) = if tb.len() == 8 && tb[2] == b':' && tb[5] == b':' {
                (
                    digits_at(t, 0, 2, what)?,
                    digits_at(t, 3, 2, what)?,
                    digits_at(t, 6, 2, what)?,
                )
            } else if tb.len() == 5 && tb[2] == b':' {
                (digits_at(t, 0, 2, what)?, digits_at(t, 3, 2, what)?, 0)
            } else if tb.len() == 6 {
                (
                    digits_at(t, 0, 2, what)?,
                    digits_at(t, 2, 2, what)?,
                    digits_at(t, 4, 2, what)?,
                )
            } else {
                return Err(Error::invalid(format!(
                    "{what}: \"{text}\" has a time that is not like 09:30:00 or 093000"
                )));
            };
            DateTime::new(year, month, day, hour, minute, second)
        }
        None if utc => {
            return Err(Error::invalid(format!(
                "{what}: \"{text}\" has a Z but no time"
            )));
        }
        None => DateTime::date(year, month, day),
    };
    value.validate(what)?;
    Ok(Parsed { value, utc })
}
