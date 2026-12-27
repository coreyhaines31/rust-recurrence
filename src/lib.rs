//! Parses iCalendar (RFC 5545) RRULE recurrence rules and lists their occurrence dates.
//!
//! "Every second Tuesday", "the last Friday of the month", and "the fourth Thursday of
//! November" become a list of dates. Everything is local "floating" time: there are no
//! time zones. The library does no I/O.
//!
//! ```
//! use recurrence::{expand, parse, parse_date_time, occurrences, Options};
//!
//! let rule = parse("FREQ=MONTHLY;BYDAY=2TU").unwrap();
//! let start = parse_date_time("2026-01-01T18:00:00", "start").unwrap().value;
//! let next = occurrences(&rule, start, &Options { max: Some(3), ..Options::default() }).unwrap();
//! let text: Vec<String> = next.iter().map(|d| d.to_string()).collect();
//! assert_eq!(text, ["2026-01-13T18:00:00", "2026-02-10T18:00:00", "2026-03-10T18:00:00"]);
//!
//! // One call that parses both strings:
//! let end = parse_date_time("2026-12-31", "end").unwrap().value;
//! let fridays = expand("FREQ=MONTHLY;BYDAY=-1FR", "2026-01-01", &Options {
//!     end: Some(end),
//!     ..Options::default()
//! })
//! .unwrap();
//! assert_eq!(fridays.len(), 12);
//! assert_eq!(fridays[0].to_string(), "2026-01-30");
//! ```

mod date;
mod expand;
mod rule;

pub use date::{
    date_of_day_number, day_number, day_of_year, days_in_month, days_in_year, is_leap_year,
    parse_date_time, weekday, weekday_of_day_number, DateTime, Error, ErrorKind, Parsed, MAX_YEAR,
    MIN_YEAR,
};
pub use expand::{expand, occurrences, Options, DEFAULT_SCAN_LIMIT, MAX_OCCURRENCES};
pub use rule::{parse, Freq, Rule, WeekdayNum, WEEKDAY_CODES};
