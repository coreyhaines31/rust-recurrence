use recurrence::{
    date_of_day_number, day_number, day_of_year, days_in_month, is_leap_year, parse_date_time,
    weekday, ErrorKind,
};

#[test]
fn day_numbers_round_trip_and_weekdays_are_right() {
    // 1970-01-01 was a Thursday, 2026-01-06 a Tuesday, 2000-02-29 a Tuesday.
    assert_eq!(weekday(1970, 1, 1), 3);
    assert_eq!(weekday(2026, 1, 6), 1);
    assert_eq!(weekday(2000, 2, 29), 1);
    assert_eq!(weekday(1, 1, 1), 0);
    let n = day_number(2024, 2, 29);
    let d = date_of_day_number(n);
    assert_eq!((d.year, d.month, d.day), (2024, 2, 29));
    assert_eq!(date_of_day_number(n + 1).month, 3);
    assert_eq!(day_number(2025, 1, 1) - day_number(2024, 1, 1), 366);
    let e = date_of_day_number(day_number(9999, 12, 31));
    assert_eq!((e.year, e.month, e.day), (9999, 12, 31));
}

#[test]
fn leap_years_follow_the_gregorian_rule() {
    assert!(is_leap_year(2024));
    assert!(is_leap_year(2000));
    assert!(!is_leap_year(1900));
    assert!(!is_leap_year(2026));
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2026, 2), 28);
    assert_eq!(days_in_month(2026, 4), 30);
    assert_eq!(day_of_year(2024, 12, 31), 366);
}

#[test]
fn parses_dates_and_date_times_in_both_spellings() {
    let a = parse_date_time("2026-01-06", "start").unwrap();
    assert!(!a.value.has_time);
    assert_eq!(a.value.to_string(), "2026-01-06");
    let b = parse_date_time("20260106T093000", "start").unwrap();
    assert!(b.value.has_time && !b.utc);
    assert_eq!(b.value.to_string(), "2026-01-06T09:30:00");
    let c = parse_date_time("2027-03-01T00:00:00Z", "until").unwrap();
    assert!(c.utc);
    assert_eq!(c.value.format_basic(), "20270301T000000");
    let d = parse_date_time("2026-01-06T09:30", "start").unwrap();
    assert_eq!((d.value.minute, d.value.second), (30, 0));
    let e = parse_date_time(" 2026-01-06t09:30:00z ", "start").unwrap();
    assert!(e.utc && e.value.hour == 9);
}

#[test]
fn rejects_impossible_dates() {
    let bad = [
        "2026-02-29",
        "2026-13-01",
        "2026-1-6",
        "20260106T250000",
        "hello",
        "",
        "2026-01-06Z",
        "0000-01-01",
    ];
    for s in bad {
        let err = parse_date_time(s, "start").unwrap_err();
        assert_eq!(err.kind, ErrorKind::Invalid, "{s}");
    }
    let leap_second = parse_date_time("2026-01-06T23:59:60", "start").unwrap_err();
    assert_eq!(leap_second.kind, ErrorKind::Unsupported);
    assert_eq!(
        parse_date_time("2026-02-30", "--start")
            .unwrap_err()
            .message,
        "--start: 2026-02-30 is not a real date (day 30 of a 28-day month)"
    );
}
