//! Listing the occurrences of a rule, in order, with limits so no rule runs forever.

use crate::date::{
    date_of_day_number, day_number, day_of_year, days_in_month, days_in_year, parse_date_time,
    weekday_of_day_number, DateTime, Error, ErrorKind, MAX_YEAR,
};
use crate::rule::{parse, Freq, Rule, WeekdayNum};

/// The most occurrences one call returns. A larger result fails with [`ErrorKind::TooMany`].
pub const MAX_OCCURRENCES: u64 = 100_000;

/// How many periods (years, months, weeks, days, hours, minutes or seconds, by FREQ) a call
/// scans by default before it gives up with [`ErrorKind::ScanLimit`].
pub const DEFAULT_SCAN_LIMIT: u64 = 5_000_000;

/// What to list besides the rule itself. At least one of the rule's COUNT or UNTIL, `max`,
/// or `end` must be set, or [`occurrences`] fails with [`ErrorKind::MissingLimit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Return at most this many occurrences (after EXDATE and RDATE are applied).
    pub max: Option<u64>,
    /// Return nothing later than this. A date with no time includes that whole day.
    pub end: Option<DateTime>,
    /// Return only occurrences strictly later than this. COUNT still counts from the start.
    pub after: Option<DateTime>,
    /// EXDATE values to remove. A date with no time removes every occurrence on that day.
    pub exdates: Vec<DateTime>,
    /// RDATE values to add. Values before the start or past the limits are left out.
    pub rdates: Vec<DateTime>,
    /// Fail with [`ErrorKind::ScanLimit`] after scanning this many periods.
    pub scan_limit: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            max: None,
            end: None,
            after: None,
            exdates: Vec::new(),
            rdates: Vec::new(),
            scan_limit: DEFAULT_SCAN_LIMIT,
        }
    }
}

/// The rule, filled in with the defaults RFC 5545 takes from the start.
struct Plan {
    freq: Freq,
    interval: i64,
    has_time: bool,
    months: Vec<i64>,
    weeknos: Vec<i64>,
    weekdays: Vec<i64>,
    nth: Vec<WeekdayNum>,
    nth_in_year: bool,
    monthdays: Vec<i64>,
    yeardays: Vec<i64>,
    hours: Vec<i64>,
    minutes: Vec<i64>,
    seconds: Vec<i64>,
    setpos: Vec<i64>,
    wkst: i64,
}

/// `given`, or `[fallback]` when `given` is empty and the part takes its default from the start.
fn given_or(given: &[i64], use_default: bool, fallback: i64) -> Vec<i64> {
    if given.is_empty() && use_default {
        vec![fallback]
    } else {
        given.to_vec()
    }
}

impl Plan {
    fn new(rule: &Rule, start: DateTime) -> Result<Plan, Error> {
        let rank = rule.freq.rank();
        if !start.has_time && rank < Freq::Daily.rank() {
            return Err(Error::invalid(format!(
                "FREQ={} needs a start with a time of day, such as 2026-01-06T09:00:00",
                rule.freq.name()
            )));
        }
        if !start.has_time
            && (!rule.by_hour.is_empty()
                || !rule.by_minute.is_empty()
                || !rule.by_second.is_empty())
        {
            return Err(Error::invalid(
                "BYHOUR, BYMINUTE and BYSECOND need a start with a time of day",
            ));
        }
        let mut months = rule.by_month.clone();
        let mut monthdays = rule.by_month_day.clone();
        let (nth, every): (Vec<WeekdayNum>, Vec<WeekdayNum>) =
            rule.by_day.iter().partition(|d| d.ordinal != 0);
        let mut weekdays: Vec<i64> = every.iter().map(|d| d.weekday).collect();
        let no_day_parts = rule.by_week_no.is_empty()
            && rule.by_year_day.is_empty()
            && rule.by_month_day.is_empty()
            && rule.by_day.is_empty();
        if no_day_parts {
            match rule.freq {
                Freq::Yearly => {
                    if months.is_empty() {
                        months.push(start.month);
                    }
                    monthdays.push(start.day);
                }
                Freq::Monthly => monthdays.push(start.day),
                Freq::Weekly => weekdays.push(start.weekday()),
                _ => {}
            }
        }
        Ok(Plan {
            freq: rule.freq,
            interval: rule.interval,
            has_time: start.has_time,
            months,
            weeknos: rule.by_week_no.clone(),
            weekdays,
            nth,
            nth_in_year: rule.freq == Freq::Yearly && rule.by_month.is_empty(),
            monthdays,
            yeardays: rule.by_year_day.clone(),
            hours: given_or(&rule.by_hour, rank > 2, start.hour),
            minutes: given_or(&rule.by_minute, rank > 1, start.minute),
            seconds: given_or(&rule.by_second, rank > 0, start.second),
            setpos: rule.by_set_pos.clone(),
            wkst: rule.wkst,
        })
    }

    /// True when day `z` (in calendar year `year`) falls in one of the BYWEEKNO weeks.
    fn week_no_matches(&self, z: i64, year: i64) -> bool {
        let week_year = if z < week_one_start(year, self.wkst) {
            year - 1
        } else if z >= week_one_start(year + 1, self.wkst) {
            year + 1
        } else {
            year
        };
        let first = week_one_start(week_year, self.wkst);
        let n = (z - first) / 7 + 1;
        let total = (week_one_start(week_year + 1, self.wkst) - first) / 7;
        self.weeknos.contains(&n) || self.weeknos.contains(&(n - total - 1))
    }

    /// True when day `z` passes every date filter of the plan.
    fn day_matches(&self, z: i64) -> bool {
        let d = date_of_day_number(z);
        if !self.months.is_empty() && !self.months.contains(&d.month) {
            return false;
        }
        if !self.weeknos.is_empty() && !self.week_no_matches(z, d.year) {
            return false;
        }
        if !self.weekdays.is_empty() || !self.nth.is_empty() {
            let wd = weekday_of_day_number(z);
            let hit = self.weekdays.contains(&wd)
                || (!self.nth.is_empty() && {
                    // The weekday's position counted from the start and from the end of the
                    // year (yearly with no BYMONTH) or of the month.
                    let (pos, neg) = if self.nth_in_year {
                        let yday = day_of_year(d.year, d.month, d.day);
                        ((yday - 1) / 7 + 1, -((days_in_year(d.year) - yday) / 7 + 1))
                    } else {
                        let dim = days_in_month(d.year, d.month);
                        ((d.day - 1) / 7 + 1, -((dim - d.day) / 7 + 1))
                    };
                    self.nth
                        .iter()
                        .any(|n| n.weekday == wd && (n.ordinal == pos || n.ordinal == neg))
                });
            if !hit {
                return false;
            }
        }
        if !self.monthdays.is_empty() {
            let dim = days_in_month(d.year, d.month);
            if !self.monthdays.contains(&d.day) && !self.monthdays.contains(&(d.day - dim - 1)) {
                return false;
            }
        }
        if !self.yeardays.is_empty() {
            let yday = day_of_year(d.year, d.month, d.day);
            let from_end = yday - days_in_year(d.year) - 1;
            if !self.yeardays.contains(&yday) && !self.yeardays.contains(&from_end) {
                return false;
            }
        }
        true
    }

    /// Adds day `z` at every BYHOUR, BYMINUTE and BYSECOND time, in order.
    fn push_times(&self, z: i64, out: &mut Vec<DateTime>) {
        let date = date_of_day_number(z);
        for &hour in &self.hours {
            for &minute in &self.minutes {
                for &second in &self.seconds {
                    out.push(DateTime {
                        hour,
                        minute,
                        second,
                        has_time: self.has_time,
                        ..date
                    });
                }
            }
        }
    }

    /// Adds every matching day from `first` for `n` days.
    fn push_days(&self, first: i64, n: i64, out: &mut Vec<DateTime>) {
        for z in first..first + n {
            if self.day_matches(z) {
                self.push_times(z, out);
            }
        }
    }
}

/// The day number where week 1 of `year` starts: the first week, starting on `wkst`,
/// with at least four days in the year.
fn week_one_start(year: i64, wkst: i64) -> i64 {
    let jan1 = day_number(year, 1, 1);
    let off = (7 - weekday_of_day_number(jan1) + wkst) % 7;
    if off >= 4 {
        jan1 + off - 7
    } else {
        jan1 + off
    }
}

/// Keeps only the BYSETPOS positions of one period's candidates.
fn select_positions(cands: Vec<DateTime>, setpos: &[i64]) -> Vec<DateTime> {
    if setpos.is_empty() {
        return cands;
    }
    let n = cands.len() as i64;
    let mut idx: Vec<i64> = setpos
        .iter()
        .map(|&pos| if pos > 0 { pos - 1 } else { n + pos })
        .filter(|i| (0..n).contains(i))
        .collect();
    idx.sort_unstable();
    idx.dedup();
    idx.into_iter().map(|i| cands[i as usize]).collect()
}

/// The latest key a limit allows: the value itself, or the end of the day for a date.
fn limit_key(d: DateTime) -> i64 {
    if d.has_time {
        d.key()
    } else {
        d.key() + 86_399
    }
}

/// How far the rule's own expansion may go.
struct Bounds {
    /// Caps how many occurrences the rule produces (COUNT).
    count: u64,
    /// Caps how many occurrences are returned.
    keep: u64,
    /// The latest key allowed.
    bound: i64,
    /// Values at or before this key count toward `count` but are not returned.
    after_key: i64,
    scan_limit: u64,
}

/// The rule's own occurrences from `start`, in order.
fn expand_rule(p: &Plan, start: DateTime, b: &Bounds) -> Result<Vec<DateTime>, Error> {
    let mut out: Vec<DateTime> = Vec::new();
    if b.count == 0 || b.keep == 0 {
        return Ok(out);
    }
    let start_key = start.key();
    let last_day = day_number(MAX_YEAR, 12, 31);
    let mut produced: u64 = 0;
    let (mut y, mut m) = (start.year, start.month);
    let mut day = start.days();
    let mut t = start_key;
    let mut scanned: u64 = 0;
    loop {
        scanned += 1;
        if scanned > b.scan_limit {
            return Err(Error::new(
                ErrorKind::ScanLimit,
                format!(
                    "scanned {} periods without reaching a limit; the rule may never match, or needs a closer end date",
                    b.scan_limit
                ),
            ));
        }
        let mut cands: Vec<DateTime> = Vec::new();
        let period_start: i64;
        match p.freq {
            Freq::Yearly => {
                if y > MAX_YEAR {
                    break;
                }
                period_start = day_number(y, 1, 1) * 86_400;
                for mo in 1..=12 {
                    if p.months.is_empty() || p.months.contains(&mo) {
                        p.push_days(day_number(y, mo, 1), days_in_month(y, mo), &mut cands);
                    }
                }
                y += p.interval;
            }
            Freq::Monthly => {
                if y > MAX_YEAR {
                    break;
                }
                let first = day_number(y, m, 1);
                period_start = first * 86_400;
                p.push_days(first, days_in_month(y, m), &mut cands);
                m += p.interval;
                y += (m - 1) / 12;
                m = (m - 1) % 12 + 1;
            }
            Freq::Weekly => {
                if day > last_day {
                    break;
                }
                period_start = day * 86_400;
                // From `day` to the end of its week (the day before the next WKST).
                let mut z = day;
                for _ in 0..7 {
                    if z > last_day {
                        break;
                    }
                    if p.day_matches(z) {
                        p.push_times(z, &mut cands);
                    }
                    z += 1;
                    if weekday_of_day_number(z) == p.wkst {
                        break;
                    }
                }
                day = day - (weekday_of_day_number(day) - p.wkst + 7) % 7 + p.interval * 7;
            }
            Freq::Daily => {
                if day > last_day {
                    break;
                }
                period_start = day * 86_400;
                if p.day_matches(day) {
                    p.push_times(day, &mut cands);
                }
                day += p.interval;
            }
            Freq::Hourly | Freq::Minutely | Freq::Secondly => {
                if t >= (last_day + 1) * 86_400 {
                    break;
                }
                period_start = t;
                let unit = match p.freq {
                    Freq::Hourly => 3600,
                    Freq::Minutely => 60,
                    _ => 1,
                };
                let step = p.interval * unit;
                let z = t / 86_400;
                let second_of_day = t % 86_400;
                let (h, mi, se) = (
                    second_of_day / 3600,
                    second_of_day % 3600 / 60,
                    second_of_day % 60,
                );
                // The first second that could match, when this period does not.
                let mut skip_to = t + 1;
                if !p.day_matches(z) {
                    skip_to = (z + 1) * 86_400;
                } else if !p.hours.is_empty() && !p.hours.contains(&h) {
                    skip_to = (t / 3600 + 1) * 3600;
                } else if p.freq != Freq::Hourly
                    && !p.minutes.is_empty()
                    && !p.minutes.contains(&mi)
                {
                    skip_to = (t / 60 + 1) * 60;
                } else if p.freq == Freq::Secondly
                    && !p.seconds.is_empty()
                    && !p.seconds.contains(&se)
                {
                    // Only the next second could match.
                } else {
                    let date = date_of_day_number(z);
                    let at = |minute, second| {
                        DateTime::new(date.year, date.month, date.day, h, minute, second)
                    };
                    match p.freq {
                        Freq::Hourly => {
                            for &mm in &p.minutes {
                                for &ss in &p.seconds {
                                    cands.push(at(mm, ss));
                                }
                            }
                        }
                        Freq::Minutely => {
                            for &ss in &p.seconds {
                                cands.push(at(mi, ss));
                            }
                        }
                        _ => cands.push(DateTime::from_key(t)),
                    }
                }
                t += (skip_to - t + step - 1) / step * step;
            }
        }
        if period_start > b.bound {
            break;
        }
        for c in select_positions(cands, &p.setpos) {
            let k = c.key();
            if k < start_key {
                continue;
            }
            if k > b.bound {
                return Ok(out);
            }
            produced += 1;
            if k > b.after_key {
                out.push(c);
                if out.len() as u64 > MAX_OCCURRENCES {
                    return Err(Error::new(
                        ErrorKind::TooMany,
                        format!("the rule has more than {MAX_OCCURRENCES} occurrences in range; set a smaller count or a closer end date"),
                    ));
                }
            }
            if produced >= b.count || out.len() as u64 >= b.keep {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

fn excluded(c: &DateTime, exdates: &[DateTime]) -> bool {
    exdates.iter().any(|e| {
        if e.has_time {
            e.key() == c.key()
        } else {
            e.days() == c.days()
        }
    })
}

/// Lists the occurrences of `rule` starting at `start` (DTSTART), in order, with EXDATE and
/// RDATE applied. The start is included only when it matches the rule, as most calendar
/// libraries do. Fails with [`ErrorKind::MissingLimit`] when nothing bounds the rule.
pub fn occurrences(rule: &Rule, start: DateTime, opts: &Options) -> Result<Vec<DateTime>, Error> {
    start.validate("start")?;
    if rule.count.is_none() && rule.until.is_none() && opts.max.is_none() && opts.end.is_none() {
        return Err(Error::new(
            ErrorKind::MissingLimit,
            "the rule has no COUNT or UNTIL, so give a maximum count or an end date",
        ));
    }
    let max = opts.max.unwrap_or(MAX_OCCURRENCES);
    if max > MAX_OCCURRENCES {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!("a maximum count of {max} is more than the limit of {MAX_OCCURRENCES}"),
        ));
    }
    let mut bound = rule.until.map_or(i64::MAX, limit_key);
    if let Some(e) = opts.end {
        e.validate("end")?;
        bound = bound.min(limit_key(e));
    }
    let mut after_key = -1;
    if let Some(a) = opts.after {
        a.validate("after")?;
        after_key = a.key();
    }
    for e in &opts.exdates {
        e.validate("EXDATE")?;
    }
    for r in &opts.rdates {
        r.validate("RDATE")?;
    }
    let plan = Plan::new(rule, start)?;
    let bounds = Bounds {
        count: rule.count.map_or(u64::MAX, |c| c as u64),
        keep: max + opts.exdates.len() as u64,
        bound,
        after_key,
        scan_limit: opts.scan_limit,
    };
    let mut found = expand_rule(&plan, start, &bounds)?;
    let start_key = start.key();
    found.extend(opts.rdates.iter().filter(|r| {
        let k = r.key();
        k >= start_key && k <= bound && k > after_key
    }));
    found.sort_by_key(DateTime::key);

    let mut out: Vec<DateTime> = Vec::new();
    for c in found {
        if excluded(&c, &opts.exdates) || out.last().is_some_and(|l| l.key() == c.key()) {
            continue;
        }
        if out.len() as u64 >= max {
            break;
        }
        out.push(c);
    }
    Ok(out)
}

/// Parses `rule` and `start` and lists the occurrences: the one-call form of [`parse`],
/// [`parse_date_time`] and [`occurrences`].
pub fn expand(rule: &str, start: &str, opts: &Options) -> Result<Vec<DateTime>, Error> {
    let r = parse(rule)?;
    let s = parse_date_time(start, "start")?;
    if s.utc {
        return Err(Error::unsupported(
            "start: time zones (including Z) are not supported in v1; give a local date or date-time",
        ));
    }
    occurrences(&r, s.value, opts)
}
