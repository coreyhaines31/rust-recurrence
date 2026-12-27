// Expected values come from python-dateutil 2.9 and the RFC 5545 examples, not from this code.

use recurrence::{
    expand, occurrences, parse, parse_date_time, DateTime, ErrorKind, Options, MAX_OCCURRENCES,
};

fn joined(v: &[DateTime]) -> String {
    v.iter()
        .map(|d| d.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn date(text: &str) -> DateTime {
    parse_date_time(text, "test").unwrap().value
}

fn first_n(rule: &str, start: &str, n: u64) -> String {
    let opts = Options {
        max: Some(n),
        ..Options::default()
    };
    joined(&expand(rule, start, &opts).unwrap())
}

fn all_of(rule: &str, start: &str) -> String {
    joined(&expand(rule, start, &Options::default()).unwrap())
}

fn kind_of(rule: &str, start: &str, opts: Options) -> Option<ErrorKind> {
    expand(rule, start, &opts).err().map(|e| e.kind)
}

#[test]
fn every_second_tuesday() {
    assert_eq!(
        first_n("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU", "2026-01-06", 5),
        "2026-01-06 2026-01-20 2026-02-03 2026-02-17 2026-03-03"
    );
}

#[test]
fn second_tuesday_of_the_month() {
    assert_eq!(
        all_of("FREQ=MONTHLY;BYDAY=2TU;COUNT=4", "2026-01-01"),
        "2026-01-13 2026-02-10 2026-03-10 2026-04-14"
    );
}

#[test]
fn last_friday_of_the_month_through_an_end_date() {
    let r = parse("FREQ=MONTHLY;BYDAY=-1FR").unwrap();
    let opts = Options {
        end: Some(date("2026-12-31")),
        ..Options::default()
    };
    let got = occurrences(&r, date("2026-01-01"), &opts).unwrap();
    assert_eq!(joined(&got), "2026-01-30 2026-02-27 2026-03-27 2026-04-24 2026-05-29 2026-06-26 2026-07-31 2026-08-28 2026-09-25 2026-10-30 2026-11-27 2026-12-25");
}

#[test]
fn fourth_thursday_of_november() {
    assert_eq!(
        first_n("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", "2026-01-01", 3),
        "2026-11-26 2027-11-25 2028-11-23"
    );
}

#[test]
fn count_limits_the_rule_and_the_smaller_of_count_and_max_wins() {
    assert_eq!(all_of("FREQ=DAILY;COUNT=10", "2026-01-30"), "2026-01-30 2026-01-31 2026-02-01 2026-02-02 2026-02-03 2026-02-04 2026-02-05 2026-02-06 2026-02-07 2026-02-08");
    assert_eq!(
        first_n("FREQ=DAILY;COUNT=10", "2026-01-30", 2),
        "2026-01-30 2026-01-31"
    );
    assert_eq!(
        first_n("FREQ=DAILY;COUNT=3", "2026-01-30", 50),
        "2026-01-30 2026-01-31 2026-02-01"
    );
}

#[test]
fn until_is_inclusive_and_compares_the_time_of_day() {
    assert_eq!(all_of("FREQ=WEEKLY;UNTIL=20270301T000000Z", "2027-02-01T00:00:00"), "2027-02-01T00:00:00 2027-02-08T00:00:00 2027-02-15T00:00:00 2027-02-22T00:00:00 2027-03-01T00:00:00");
    assert_eq!(
        all_of("FREQ=WEEKLY;UNTIL=20270301T000000Z", "2027-02-01T09:00:00"),
        "2027-02-01T09:00:00 2027-02-08T09:00:00 2027-02-15T09:00:00 2027-02-22T09:00:00"
    );
    assert_eq!(all_of("FREQ=WEEKLY;UNTIL=20270301", "2027-02-01T09:00:00"), "2027-02-01T09:00:00 2027-02-08T09:00:00 2027-02-15T09:00:00 2027-02-22T09:00:00 2027-03-01T09:00:00");
}

#[test]
fn monthly_on_the_31st_skips_months_without_a_31st() {
    assert_eq!(
        all_of("FREQ=MONTHLY;COUNT=7", "2026-01-31"),
        "2026-01-31 2026-03-31 2026-05-31 2026-07-31 2026-08-31 2026-10-31 2026-12-31"
    );
    assert_eq!(
        first_n("FREQ=MONTHLY;BYMONTHDAY=31", "2026-01-01", 3),
        "2026-01-31 2026-03-31 2026-05-31"
    );
}

#[test]
fn the_last_day_of_the_month_includes_february_29() {
    assert_eq!(
        first_n("FREQ=MONTHLY;BYMONTHDAY=-1", "2024-01-31", 3),
        "2024-01-31 2024-02-29 2024-03-31"
    );
}

#[test]
fn february_29_yearly_only_lands_in_leap_years_and_skips_2100() {
    assert_eq!(
        first_n("FREQ=YEARLY", "2024-02-29", 3),
        "2024-02-29 2028-02-29 2032-02-29"
    );
    assert_eq!(
        first_n("FREQ=YEARLY", "2096-02-29", 3),
        "2096-02-29 2104-02-29 2108-02-29"
    );
}

#[test]
fn wkst_changes_which_days_share_a_week_when_the_interval_is_two_weeks() {
    // RFC 5545 section 3.8.5.3: the same rule with WKST=MO and WKST=SU.
    assert_eq!(
        all_of(
            "FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO",
            "1997-08-05"
        ),
        "1997-08-05 1997-08-10 1997-08-19 1997-08-24"
    );
    assert_eq!(
        all_of(
            "FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU",
            "1997-08-05"
        ),
        "1997-08-05 1997-08-17 1997-08-19 1997-08-31"
    );
}

#[test]
fn bysetpos_picks_the_last_weekday_of_the_month() {
    assert_eq!(
        first_n(
            "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
            "2026-01-01",
            3
        ),
        "2026-01-30 2026-02-27 2026-03-31"
    );
}

#[test]
fn byweekno_and_byyearday() {
    assert_eq!(
        first_n("FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO", "1997-01-01", 3),
        "1997-05-12 1998-05-11 1999-05-17"
    );
    assert_eq!(
        first_n("FREQ=YEARLY;BYWEEKNO=1,-1;BYDAY=MO,SU", "2026-01-01", 8),
        "2026-01-04 2026-12-28 2027-01-03 2027-01-04 2027-01-10 2027-12-27 2028-01-02 2028-01-03"
    );
    assert_eq!(
        first_n(
            "FREQ=YEARLY;INTERVAL=3;BYYEARDAY=1,100,200",
            "1997-01-01",
            5
        ),
        "1997-01-01 1997-04-10 1997-07-19 2000-01-01 2000-04-09"
    );
}

#[test]
fn yearly_ordinals_count_within_the_year() {
    assert_eq!(
        first_n("FREQ=YEARLY;BYDAY=-1SU", "2026-01-01", 2),
        "2026-12-27 2027-12-26"
    );
    assert_eq!(
        first_n("FREQ=YEARLY;BYDAY=20MO", "2026-01-01", 2),
        "2026-05-18 2027-05-17"
    );
    assert_eq!(
        first_n(
            "FREQ=MONTHLY;INTERVAL=2;BYDAY=TU;BYMONTHDAY=13",
            "2026-01-01",
            3
        ),
        "2026-01-13 2027-07-13 2029-03-13"
    );
}

#[test]
fn times_of_day_hourly_minutely_secondly_and_daily_with_byhour() {
    assert_eq!(
        first_n("FREQ=HOURLY;INTERVAL=3", "2026-01-01T22:00:00", 3),
        "2026-01-01T22:00:00 2026-01-02T01:00:00 2026-01-02T04:00:00"
    );
    assert_eq!(first_n("FREQ=MINUTELY;INTERVAL=20;BYHOUR=9,10", "2026-01-01T09:00:00", 7), "2026-01-01T09:00:00 2026-01-01T09:20:00 2026-01-01T09:40:00 2026-01-01T10:00:00 2026-01-01T10:20:00 2026-01-01T10:40:00 2026-01-02T09:00:00");
    assert_eq!(
        first_n(
            "FREQ=DAILY;BYHOUR=9,17;BYMINUTE=30",
            "2026-01-01T00:00:00",
            3
        ),
        "2026-01-01T09:30:00 2026-01-01T17:30:00 2026-01-02T09:30:00"
    );
    assert_eq!(
        first_n(
            "FREQ=SECONDLY;INTERVAL=45;BYMINUTE=0",
            "2026-01-01T09:00:00",
            4
        ),
        "2026-01-01T09:00:00 2026-01-01T09:00:45 2026-01-01T10:00:00 2026-01-01T10:00:45"
    );
}

#[test]
fn exdate_removes_and_rdate_adds_and_max_counts_the_final_set() {
    let r = parse("FREQ=WEEKLY;BYDAY=TU").unwrap();
    let opts = Options {
        max: Some(4),
        exdates: vec![date("2026-01-13")],
        rdates: vec![date("2026-01-08"), date("2025-12-01")],
        ..Options::default()
    };
    let got = occurrences(&r, date("2026-01-06"), &opts).unwrap();
    assert_eq!(joined(&got), "2026-01-06 2026-01-08 2026-01-20 2026-01-27");
}

#[test]
fn after_skips_earlier_occurrences_but_count_still_counts_from_the_start() {
    let r = parse("FREQ=DAILY;COUNT=5").unwrap();
    let opts = Options {
        after: Some(date("2026-03-03")),
        ..Options::default()
    };
    let got = occurrences(&r, date("2026-03-01"), &opts).unwrap();
    assert_eq!(joined(&got), "2026-03-04 2026-03-05");
}

#[test]
fn a_rule_with_no_limit_fails_instead_of_looping_forever() {
    assert_eq!(
        kind_of("FREQ=WEEKLY;BYDAY=TU", "2026-01-06", Options::default()),
        Some(ErrorKind::MissingLimit)
    );
    assert_eq!(
        kind_of("FREQ=SECONDLY", "2026-01-06T00:00:00", Options::default()),
        Some(ErrorKind::MissingLimit)
    );
}

#[test]
fn a_rule_that_never_matches_stops_at_the_scan_limit_or_the_last_year() {
    let opts = Options {
        max: Some(1),
        scan_limit: 1000,
        ..Options::default()
    };
    assert_eq!(
        kind_of("FREQ=MONTHLY;BYMONTH=2;BYMONTHDAY=30", "2026-01-01", opts),
        Some(ErrorKind::ScanLimit)
    );
    assert_eq!(
        first_n("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "2026-01-01", 1),
        ""
    );
}

#[test]
fn too_many_occurrences_and_bad_starts_are_refused() {
    let too_many = Options {
        max: Some(MAX_OCCURRENCES + 1),
        ..Options::default()
    };
    assert_eq!(
        kind_of("FREQ=DAILY", "2026-01-01", too_many),
        Some(ErrorKind::TooMany)
    );
    let none = Options::default;
    assert_eq!(
        kind_of("FREQ=HOURLY;COUNT=2", "2026-01-01", none()),
        Some(ErrorKind::Invalid)
    );
    assert_eq!(
        kind_of("FREQ=DAILY;BYHOUR=9;COUNT=2", "2026-01-01", none()),
        Some(ErrorKind::Invalid)
    );
    assert_eq!(
        kind_of("FREQ=DAILY;COUNT=2", "2026-01-01T09:00:00Z", none()),
        Some(ErrorKind::Unsupported)
    );
    assert_eq!(
        kind_of("FREQ=DAILY;COUNT=2", "2026-02-30", none()),
        Some(ErrorKind::Invalid)
    );
}
