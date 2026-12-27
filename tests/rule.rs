use recurrence::{parse, ErrorKind, Freq};

fn parse_kind(text: &str) -> Option<ErrorKind> {
    parse(text).err().map(|e| e.kind)
}

#[test]
fn parses_every_second_tuesday_with_or_without_the_rrule_prefix() {
    let a = parse("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU").unwrap();
    assert!(a.freq == Freq::Weekly && a.interval == 2);
    assert_eq!(a.by_day.len(), 1);
    assert_eq!((a.by_day[0].weekday, a.by_day[0].ordinal), (1, 0));
    let b = parse("RRULE:freq=weekly;interval=2;byday=tu").unwrap();
    assert_eq!(b.to_string(), "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU");
}

#[test]
fn parses_ordinals_negative_month_days_and_until() {
    let a = parse("FREQ=MONTHLY;BYDAY=-1FR").unwrap();
    assert_eq!((a.by_day[0].ordinal, a.by_day[0].weekday), (-1, 4));
    let b = parse("FREQ=YEARLY;BYMONTH=11;BYDAY=4TH").unwrap();
    assert_eq!(b.by_month[0], 11);
    assert_eq!((b.by_day[0].ordinal, b.by_day[0].weekday), (4, 3));
    let c = parse("FREQ=WEEKLY;UNTIL=20270301T000000Z").unwrap();
    let u = c.until.unwrap();
    assert!(c.until_utc && u.year == 2027 && u.month == 3 && u.has_time);
    assert_eq!(c.to_string(), "FREQ=WEEKLY;UNTIL=20270301T000000Z");
    let d = parse("FREQ=MONTHLY;BYMONTHDAY=-1,1,15,1;WKST=SU").unwrap();
    assert_eq!(d.by_month_day, [-1, 1, 15]);
    assert_eq!(d.wkst, 6);
    assert_eq!(d.to_string(), "FREQ=MONTHLY;BYMONTHDAY=-1,1,15;WKST=SU");
    // Canonical order, sorted BYDAY, and a parse of the printed form gives the same rule.
    let e: recurrence::Rule = "byday=-1fr,mo,2mo;freq=yearly;bysetpos=1;count=3;"
        .parse()
        .unwrap();
    assert_eq!(
        e.to_string(),
        "FREQ=YEARLY;COUNT=3;BYDAY=MO,2MO,-1FR;BYSETPOS=1"
    );
    assert_eq!(parse(&e.to_string()).unwrap(), e);
}

#[test]
fn rejects_invalid_rules() {
    let bad = [
        "",
        "INTERVAL=2",
        "FREQ=FORTNIGHTLY",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=DAILY;COUNT=0",
        "FREQ=DAILY;COUNT=ten",
        "FREQ=DAILY;COUNT=3;UNTIL=20270101",
        "FREQ=DAILY;FREQ=WEEKLY",
        "FREQ=WEEKLY;BYDAY=XX",
        "FREQ=WEEKLY;BYDAY=2TU",
        "FREQ=MONTHLY;BYDAY=0TU",
        "FREQ=MONTHLY;BYMONTHDAY=32",
        "FREQ=MONTHLY;BYMONTHDAY=0",
        "FREQ=YEARLY;BYMONTH=13",
        "FREQ=DAILY;BYHOUR=24",
        "FREQ=MONTHLY;BYWEEKNO=1",
        "FREQ=WEEKLY;BYMONTHDAY=1",
        "FREQ=MONTHLY;BYYEARDAY=1",
        "FREQ=YEARLY;BYWEEKNO=1;BYDAY=1MO",
        "FREQ=DAILY;BYSETPOS=1",
        "FREQ=DAILY;UNTIL=20270230",
        "FREQ=DAILY;BOGUS=1",
        "FREQ=DAILY;INTERVAL",
        "FREQ=DAILY;WKST=XY",
        "FREQ=WEEKLY;BYDAY=A€",
    ];
    for r in bad {
        assert_eq!(parse_kind(r), Some(ErrorKind::Invalid), "{r}");
    }
    assert_eq!(
        parse("freq=never").unwrap_err().message,
        "FREQ: \"NEVER\" is not SECONDLY, MINUTELY, HOURLY, DAILY, WEEKLY, MONTHLY or YEARLY"
    );
    assert_eq!(
        parse("FREQ=DAILY;COUNT=99999999999").unwrap_err().message,
        "COUNT: 99999999999 is too large"
    );
}

#[test]
fn rejects_unsupported_parts_clearly_instead_of_ignoring_them() {
    let bad = [
        "RSCALE=HEBREW;FREQ=YEARLY",
        "FREQ=MONTHLY;SKIP=FORWARD",
        "FREQ=YEARLY;BYEASTER=0",
        "FREQ=DAILY;X-NAME=1",
        "FREQ=MINUTELY;BYSECOND=60",
        "FREQ=YEARLY;BYMONTH=5L",
    ];
    for r in bad {
        assert_eq!(parse_kind(r), Some(ErrorKind::Unsupported), "{r}");
    }
}
