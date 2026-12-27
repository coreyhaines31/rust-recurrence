//! Parsing and printing RFC 5545 RRULE values.

use std::fmt;
use std::str::FromStr;

use crate::date::{parse_date_time, DateTime, Error};

/// How often the rule repeats (the FREQ part).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Freq {
    Secondly,
    Minutely,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Freq {
    /// The RFC 5545 spelling, such as `WEEKLY`.
    pub fn name(self) -> &'static str {
        match self {
            Freq::Secondly => "SECONDLY",
            Freq::Minutely => "MINUTELY",
            Freq::Hourly => "HOURLY",
            Freq::Daily => "DAILY",
            Freq::Weekly => "WEEKLY",
            Freq::Monthly => "MONTHLY",
            Freq::Yearly => "YEARLY",
        }
    }

    /// 0 for SECONDLY up to 6 for YEARLY, so a larger rank is a longer period.
    pub fn rank(self) -> i64 {
        match self {
            Freq::Secondly => 0,
            Freq::Minutely => 1,
            Freq::Hourly => 2,
            Freq::Daily => 3,
            Freq::Weekly => 4,
            Freq::Monthly => 5,
            Freq::Yearly => 6,
        }
    }
}

/// One BYDAY entry: a weekday (0 is Monday) and an optional ordinal such as 2 in `2TU`
/// or -1 in `-1FR`. An ordinal of 0 means every such weekday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeekdayNum {
    pub ordinal: i64,
    pub weekday: i64,
}

/// The two-letter RFC 5545 weekday codes, Monday first.
pub const WEEKDAY_CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

/// A parsed recurrence rule. Every list is sorted and has no duplicates.
///
/// `Display` prints the rule in canonical RFC 5545 form, without the `RRULE:` prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: i64,
    pub count: Option<i64>,
    pub until: Option<DateTime>,
    /// True when UNTIL was written with a trailing `Z`. v1 compares it as local time.
    pub until_utc: bool,
    pub by_second: Vec<i64>,
    pub by_minute: Vec<i64>,
    pub by_hour: Vec<i64>,
    pub by_day: Vec<WeekdayNum>,
    pub by_month_day: Vec<i64>,
    pub by_year_day: Vec<i64>,
    pub by_week_no: Vec<i64>,
    pub by_month: Vec<i64>,
    pub by_set_pos: Vec<i64>,
    /// The week start (WKST), 0 for Monday (the default) to 6 for Sunday.
    pub wkst: i64,
}

impl Rule {
    /// A rule with this FREQ and every other part at its default.
    pub fn new(freq: Freq) -> Self {
        Rule {
            freq,
            interval: 1,
            count: None,
            until: None,
            until_utc: false,
            by_second: Vec::new(),
            by_minute: Vec::new(),
            by_hour: Vec::new(),
            by_day: Vec::new(),
            by_month_day: Vec::new(),
            by_year_day: Vec::new(),
            by_week_no: Vec::new(),
            by_month: Vec::new(),
            by_set_pos: Vec::new(),
            wkst: 0,
        }
    }
}

fn int_of(text: &str, part: &str) -> Result<i64, Error> {
    if text.is_empty() {
        return Err(Error::invalid(format!("{part}: empty number")));
    }
    let not_a_number = || Error::invalid(format!("{part}: \"{text}\" is not a number"));
    let (negative, digits) = match text.as_bytes()[0] {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() {
        return Err(not_a_number());
    }
    let mut v: i64 = 0;
    for c in digits.bytes() {
        if !c.is_ascii_digit() {
            return Err(not_a_number());
        }
        if v > 100_000_000 {
            return Err(Error::invalid(format!("{part}: {text} is too large")));
        }
        v = v * 10 + i64::from(c - b'0');
    }
    Ok(if negative { -v } else { v })
}

/// Parses a comma list of integers, each in `lo..=hi` and, when `nonzero`, not 0.
fn int_list(text: &str, part: &str, lo: i64, hi: i64, nonzero: bool) -> Result<Vec<i64>, Error> {
    let mut out = Vec::new();
    for item in text.split(',') {
        let v = int_of(item.trim(), part)?;
        if v < lo || v > hi || (nonzero && v == 0) {
            return Err(Error::invalid(if nonzero {
                format!("{part}: {v} is out of range (1 to {hi} or -{hi} to -1)")
            } else {
                format!("{part}: {v} is out of range ({lo} to {hi})")
            }));
        }
        out.push(v);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn weekday_code(text: &str, part: &str) -> Result<i64, Error> {
    match WEEKDAY_CODES.iter().position(|&c| c == text) {
        Some(i) => Ok(i as i64),
        None => Err(Error::invalid(format!(
            "{part}: \"{text}\" is not a weekday (MO, TU, WE, TH, FR, SA or SU)"
        ))),
    }
}

fn by_day_list(text: &str) -> Result<Vec<WeekdayNum>, Error> {
    let mut out: Vec<WeekdayNum> = Vec::new();
    for raw in text.split(',') {
        let item = raw.trim();
        let split = item.len().checked_sub(2);
        let Some((num, code)) = split
            .filter(|&at| item.is_char_boundary(at))
            .map(|at| item.split_at(at))
        else {
            return Err(Error::invalid(format!(
                "BYDAY: \"{item}\" is not a weekday like TU, 2TU or -1FR"
            )));
        };
        let weekday = weekday_code(code, "BYDAY")?;
        let mut ordinal = 0;
        if !num.is_empty() {
            ordinal = int_of(num, "BYDAY")?;
            if ordinal == 0 || !(-53..=53).contains(&ordinal) {
                return Err(Error::invalid(format!(
                    "BYDAY: ordinal {ordinal} in \"{item}\" must be 1 to 53 or -53 to -1"
                )));
            }
        }
        let wn = WeekdayNum { ordinal, weekday };
        if !out.contains(&wn) {
            out.push(wn);
        }
    }
    out.sort_by_key(|d| (d.weekday, d.ordinal));
    Ok(out)
}

fn freq_of(text: &str) -> Result<Freq, Error> {
    Ok(match text {
        "SECONDLY" => Freq::Secondly,
        "MINUTELY" => Freq::Minutely,
        "HOURLY" => Freq::Hourly,
        "DAILY" => Freq::Daily,
        "WEEKLY" => Freq::Weekly,
        "MONTHLY" => Freq::Monthly,
        "YEARLY" => Freq::Yearly,
        _ => {
            return Err(Error::invalid(format!(
            "FREQ: \"{text}\" is not SECONDLY, MINUTELY, HOURLY, DAILY, WEEKLY, MONTHLY or YEARLY"
        )))
        }
    })
}

/// Parses an RRULE value such as `FREQ=MONTHLY;BYDAY=-1FR`, with or without a leading
/// `RRULE:`. Part names and values are case-insensitive. Unknown parts, repeated parts,
/// out-of-range values and combinations RFC 5545 forbids fail with
/// [`ErrorKind::Invalid`](crate::ErrorKind::Invalid); known parts that v1 does not
/// implement fail with [`ErrorKind::Unsupported`](crate::ErrorKind::Unsupported).
pub fn parse(text: &str) -> Result<Rule, Error> {
    let upper = text.trim().to_ascii_uppercase();
    let s = upper.strip_prefix("RRULE:").unwrap_or(&upper);
    let s = s.strip_suffix(';').unwrap_or(s);
    if s.is_empty() {
        return Err(Error::invalid(
            "empty rule: expected something like FREQ=WEEKLY;BYDAY=TU",
        ));
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut freq = None;
    let mut rule = Rule::new(Freq::Daily);
    for part in s.split(';') {
        let Some((name, value)) = part.split_once('=') else {
            return Err(Error::invalid(format!("\"{part}\" is not NAME=VALUE")));
        };
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() {
            return Err(Error::invalid(format!("\"{part}\" has no part name")));
        }
        if seen.contains(&name) {
            return Err(Error::invalid(format!("{name} appears more than once")));
        }
        seen.push(name);
        if value.is_empty() {
            return Err(Error::invalid(format!("{name} has an empty value")));
        }
        match name {
            "FREQ" => freq = Some(freq_of(value)?),
            "INTERVAL" => {
                let v = int_of(value, "INTERVAL")?;
                if v < 1 {
                    return Err(Error::invalid(format!(
                        "INTERVAL must be 1 or more, not {v}"
                    )));
                }
                rule.interval = v;
            }
            "COUNT" => {
                let v = int_of(value, "COUNT")?;
                if v < 1 {
                    return Err(Error::invalid(format!("COUNT must be 1 or more, not {v}")));
                }
                rule.count = Some(v);
            }
            "UNTIL" => {
                let p = parse_date_time(value, "UNTIL")?;
                rule.until = Some(p.value);
                rule.until_utc = p.utc;
            }
            "BYSECOND" => {
                let v = int_list(value, "BYSECOND", 0, 60, false)?;
                if v.contains(&60) {
                    return Err(Error::unsupported(
                        "BYSECOND=60 (a leap second) is not supported",
                    ));
                }
                rule.by_second = v;
            }
            "BYMINUTE" => rule.by_minute = int_list(value, "BYMINUTE", 0, 59, false)?,
            "BYHOUR" => rule.by_hour = int_list(value, "BYHOUR", 0, 23, false)?,
            "BYDAY" => rule.by_day = by_day_list(value)?,
            "BYMONTHDAY" => rule.by_month_day = int_list(value, "BYMONTHDAY", -31, 31, true)?,
            "BYYEARDAY" => rule.by_year_day = int_list(value, "BYYEARDAY", -366, 366, true)?,
            "BYWEEKNO" => rule.by_week_no = int_list(value, "BYWEEKNO", -53, 53, true)?,
            "BYMONTH" => {
                if value.ends_with('L') {
                    return Err(Error::unsupported(
                        "BYMONTH leap months (RFC 7529) are not supported",
                    ));
                }
                rule.by_month = int_list(value, "BYMONTH", 1, 12, false)?;
            }
            "BYSETPOS" => rule.by_set_pos = int_list(value, "BYSETPOS", -366, 366, true)?,
            "WKST" => rule.wkst = weekday_code(value, "WKST")?,
            "RSCALE" | "SKIP" => {
                return Err(Error::unsupported(format!(
                    "{name} (RFC 7529 non-Gregorian calendars) is not supported"
                )))
            }
            "BYEASTER" => {
                return Err(Error::unsupported(
                    "BYEASTER is a non-standard extension and is not supported",
                ))
            }
            _ if name.starts_with("X-") => {
                return Err(Error::unsupported(format!(
                    "experimental part {name} is not supported"
                )))
            }
            _ => return Err(Error::invalid(format!("unknown rule part {name}"))),
        }
    }
    let Some(freq) = freq else {
        return Err(Error::invalid("FREQ is required"));
    };
    rule.freq = freq;
    validate(&rule)?;
    Ok(rule)
}

/// Checks the combinations RFC 5545 forbids.
fn validate(rule: &Rule) -> Result<(), Error> {
    let f = rule.freq;
    if rule.count.is_some() && rule.until.is_some() {
        return Err(Error::invalid("COUNT and UNTIL cannot both be given"));
    }
    if !rule.by_week_no.is_empty() && f != Freq::Yearly {
        return Err(Error::invalid("BYWEEKNO is only allowed with FREQ=YEARLY"));
    }
    if !rule.by_year_day.is_empty() && matches!(f, Freq::Daily | Freq::Weekly | Freq::Monthly) {
        return Err(Error::invalid(format!(
            "BYYEARDAY is not allowed with FREQ={}",
            f.name()
        )));
    }
    if !rule.by_month_day.is_empty() && f == Freq::Weekly {
        return Err(Error::invalid("BYMONTHDAY is not allowed with FREQ=WEEKLY"));
    }
    let has_ordinal = rule.by_day.iter().any(|d| d.ordinal != 0);
    if has_ordinal && f != Freq::Monthly && f != Freq::Yearly {
        return Err(Error::invalid(
            "BYDAY with an ordinal (such as 2TU) is only allowed with FREQ=MONTHLY or FREQ=YEARLY",
        ));
    }
    if has_ordinal && f == Freq::Yearly && !rule.by_week_no.is_empty() {
        return Err(Error::invalid(
            "BYDAY with an ordinal cannot be combined with BYWEEKNO",
        ));
    }
    if !rule.by_set_pos.is_empty() {
        let other = !rule.by_second.is_empty()
            || !rule.by_minute.is_empty()
            || !rule.by_hour.is_empty()
            || !rule.by_day.is_empty()
            || !rule.by_month_day.is_empty()
            || !rule.by_year_day.is_empty()
            || !rule.by_week_no.is_empty()
            || !rule.by_month.is_empty();
        if !other {
            return Err(Error::invalid(
                "BYSETPOS needs another BYxxx part to select from",
            ));
        }
    }
    Ok(())
}

impl FromStr for Rule {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse(s)
    }
}

fn write_list(f: &mut fmt::Formatter<'_>, name: &str, values: &[i64]) -> fmt::Result {
    for (i, v) in values.iter().enumerate() {
        if i == 0 {
            write!(f, ";{name}={v}")?;
        } else {
            write!(f, ",{v}")?;
        }
    }
    Ok(())
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FREQ={}", self.freq.name())?;
        if let Some(u) = self.until {
            write!(f, ";UNTIL={}", u.format_basic())?;
            if self.until_utc {
                f.write_str("Z")?;
            }
        }
        if let Some(c) = self.count {
            write!(f, ";COUNT={c}")?;
        }
        if self.interval != 1 {
            write!(f, ";INTERVAL={}", self.interval)?;
        }
        write_list(f, "BYMONTH", &self.by_month)?;
        write_list(f, "BYWEEKNO", &self.by_week_no)?;
        write_list(f, "BYYEARDAY", &self.by_year_day)?;
        write_list(f, "BYMONTHDAY", &self.by_month_day)?;
        for (i, d) in self.by_day.iter().enumerate() {
            f.write_str(if i == 0 { ";BYDAY=" } else { "," })?;
            if d.ordinal != 0 {
                write!(f, "{}", d.ordinal)?;
            }
            f.write_str(WEEKDAY_CODES[d.weekday as usize])?;
        }
        write_list(f, "BYHOUR", &self.by_hour)?;
        write_list(f, "BYMINUTE", &self.by_minute)?;
        write_list(f, "BYSECOND", &self.by_second)?;
        write_list(f, "BYSETPOS", &self.by_set_pos)?;
        if self.wkst != 0 {
            write!(f, ";WKST={}", WEEKDAY_CODES[self.wkst as usize])?;
        }
        Ok(())
    }
}
