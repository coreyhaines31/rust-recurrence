//! Parses iCalendar (RFC 5545) RRULE recurrence rules and lists their occurrence dates.

mod date;
mod rule;

pub use date::{
    date_of_day_number, day_number, day_of_year, days_in_month, days_in_year, is_leap_year,
    parse_date_time, weekday, weekday_of_day_number, DateTime, Error, ErrorKind, Parsed,
    MAX_YEAR, MIN_YEAR,
};
pub use rule::{parse, Freq, Rule, WeekdayNum, WEEKDAY_CODES};
