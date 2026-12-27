# rust-recurrence

A Rust library and CLI that parses iCalendar (RFC 5545) RRULE recurrence rules and lists their occurrence dates. "Every second Tuesday", "the last Friday of the month", and "the fourth Thursday of November" become a list of dates.

This is the Rust version of [blood-recurrence](https://github.com/coreyhaines31/blood-recurrence), with the same behavior, CLI, and output. There is also a Go version, [go-recurrence](https://github.com/coreyhaines31/go-recurrence).

It is a library first, made to be called from other Rust code. `recur` is a small command-line front end to it. It makes no network calls, sends no analytics, and needs no account.

## Build

You need Rust 1.85 or newer.

```sh
cargo test
cargo build --release
./target/release/recur --help
```

The crate (`recurrence`) has two targets:

- `src/lib.rs`: the library, which does no I/O.
- `src/main.rs`: the `recur` command, which only reads its arguments and writes to stdout and stderr.

### Dependencies

None. The library and CLI use only the Rust standard library; JSON output is written by hand.

## CLI

```sh
$ recur "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU" --start 2026-01-06 --count 5
2026-01-06
2026-01-20
2026-02-03
2026-02-17
2026-03-03

$ recur "FREQ=MONTHLY;BYDAY=-1FR" --start 2026-01-01 --until 2026-12-31 --json
{"rule":"FREQ=MONTHLY;BYDAY=-1FR","start":"2026-01-01","count":12,"occurrences":["2026-01-30","2026-02-27","2026-03-27","2026-04-24","2026-05-29","2026-06-26","2026-07-31","2026-08-28","2026-09-25","2026-10-30","2026-11-27","2026-12-25"]}

$ recur "RRULE:FREQ=DAILY;BYHOUR=9,17;BYMINUTE=30" --start 2026-01-01T00:00:00 --count 3
2026-01-01T09:30:00
2026-01-01T17:30:00
2026-01-02T09:30:00

$ recur "FREQ=WEEKLY;BYDAY=TU" --start 2026-01-06
recur: the rule has no COUNT or UNTIL, so give a maximum count or an end date
Try 'recur --help' for usage.
$ echo $?
2
```

Options:

| Option | Meaning |
|---|---|
| `--start DATE` | The first date (DTSTART). Required. |
| `--count N` | List at most N dates (1 to 100000). |
| `--until DATE` | List nothing after DATE. A date with no time includes that whole day. |
| `--after DATE` | List only dates strictly after DATE, such as "the next runs after now". |
| `--exdate DATES` | Leave out these dates (EXDATE). A comma list; repeatable. |
| `--rdate DATES` | Add these dates (RDATE). A comma list; repeatable. |
| `--json` | Print JSON. Errors print `{"error":{"kind":...,"message":...}}`. |
| `-h`, `--help` | Print help. |
| `--version` | Print the version. |

Options also take `--name=value`. Dates are `2026-01-06`, `20260106`, `2026-01-06T09:30:00`, `2026-01-06T09:30`, or `20260106T093000`. The exit status is 0 on success and 2 on a bad rule, date, or option.

## Library

Add the crate to another Rust project. There are no release tags yet, so pin a commit:

```toml
[dependencies]
recurrence = { git = "https://github.com/coreyhaines31/rust-recurrence", rev = "<commit-sha>" }
```

Then:

```rust
use recurrence::{expand, occurrences, parse, parse_date_time, DateTime, Error, Options};

fn next_meetings() -> Result<Vec<String>, Error> {
    let rule = parse("FREQ=MONTHLY;BYDAY=2TU")?;
    let start = parse_date_time("2026-01-01T18:00:00", "start")?.value;
    let opts = Options { max: Some(3), ..Options::default() };
    let dates = occurrences(&rule, start, &opts)?;
    Ok(dates.iter().map(|d| d.to_string()).collect())
}

// One call that parses both strings:
fn last_fridays() -> Result<Vec<DateTime>, Error> {
    let end = parse_date_time("2026-12-31", "end")?.value;
    let opts = Options { end: Some(end), ..Options::default() };
    expand("FREQ=MONTHLY;BYDAY=-1FR", "2026-01-01", &opts)
}
```

The main API:

| Item | What it does |
|---|---|
| `parse(text) -> Result<Rule, Error>` | Parses an RRULE value, with or without `RRULE:`. `Rule` also implements `FromStr`. |
| `Rule`'s `Display` (`rule.to_string()`) | Prints the rule in canonical form. |
| `parse_date_time(text, what) -> Result<Parsed, Error>` | Parses a date or date-time; `.value` is the `DateTime`, `.utc` says whether it ended in `Z`. |
| `occurrences(&rule, start, &Options) -> Result<Vec<DateTime>, Error>` | Lists occurrences in order. |
| `expand(rule_text, start_text, &Options)` | `parse`, `parse_date_time`, and `occurrences` in one call. |
| `Options { max, end, after, exdates, rdates, scan_limit }` | Limits, EXDATE, and RDATE. All optional; start from `Options::default()`. |
| `DateTime { year, month, day, hour, minute, second, has_time }` | A local date or date-time; `to_string()` gives ISO 8601 text, `.format_basic()` RFC 5545 text. `DateTime::date` and `DateTime::new` build one. |
| `Error { kind, message }` | The one failure type. `kind` is `ErrorKind::Invalid`, `Unsupported`, `MissingLimit`, `TooMany`, or `ScanLimit`. |

Calendar helpers are public too: `is_leap_year`, `days_in_month`, `days_in_year`, `day_of_year`, `weekday`, `day_number`, and `date_of_day_number`.

## What v1 supports

All RFC 5545 RRULE parts: `FREQ` (SECONDLY to YEARLY), `INTERVAL`, `COUNT`, `UNTIL`, `BYSECOND`, `BYMINUTE`, `BYHOUR`, `BYDAY` (with ordinals such as `2TU` and `-1FR`), `BYMONTHDAY` (including negative days), `BYYEARDAY`, `BYWEEKNO`, `BYMONTH`, `BYSETPOS`, and `WKST`.

Behavior worth knowing:

- **Limits are required.** A call needs the rule's COUNT or UNTIL, a maximum count, or an end date. Otherwise it fails with `MissingLimit`. One call returns at most 100,000 occurrences (`TooMany` past that), and it gives up with `ScanLimit` after scanning 5,000,000 periods (a period is one year, month, week, day, hour, minute, or second, by FREQ). Expansion stops after year 9999.
- **Month ends and leap days.** Monthly on the 31st skips months without a 31st, and yearly on February 29 lands only in leap years, as RFC 5545 says. Invalid dates are skipped, never moved to a nearby day.
- **DTSTART is listed only when it matches the rule**, as python-dateutil and most calendar libraries do. RFC 5545 leaves a start that does not match the rule undefined.
- **COUNT counts the rule's own occurrences.** The caller's maximum count applies to the final list after EXDATE and RDATE.
- **EXDATE and RDATE are included** as options. A date-only EXDATE removes every occurrence on that day. RDATE values before the start or past the limits are left out.
- **UNTIL and end dates are inclusive.** A date with no time includes the whole day.
- **Rules are strict.** Unknown parts, repeated parts, out-of-range values, and combinations RFC 5545 forbids (COUNT with UNTIL, BYWEEKNO outside YEARLY, BYMONTHDAY with WEEKLY, BYYEARDAY with DAILY, WEEKLY, or MONTHLY, ordinal BYDAY outside MONTHLY and YEARLY, BYSETPOS alone) fail with `Invalid`.

## Limits of v1

- **No time zones.** Everything is local "floating" time. `TZID` is not supported. A `Z` on UNTIL is accepted and compared as the same clock time as the start, with no conversion. A `Z` on the start is refused. There are no daylight saving time adjustments.
- **Only the RRULE value.** It does not parse whole iCalendar files, `VEVENT`s, or `DTSTART:`, `EXDATE:`, and `RDATE:` property lines. Pass those values through the API or CLI options instead. `EXRULE` (deprecated in RFC 5545) is not supported.
- **Refused as unsupported:** `RSCALE` and `SKIP` (RFC 7529 non-Gregorian calendars), leap months such as `BYMONTH=5L`, `BYEASTER` (a non-standard extension), `X-` parts, and leap seconds (`BYSECOND=60`).
- **Gregorian years 1 to 9999 only.**
- Sub-daily rules whose BYxxx parts rarely match can hit the scan limit. Give a closer end date or raise `Options::scan_limit`.

## Data

No dataset is bundled. Recurrence expansion and calendar math are computed from the RFC 5545 definitions and the Gregorian calendar rules, written for this library. No standards text is copied. The test expectations come from the RFC 5545 examples and were cross-checked against [python-dateutil](https://github.com/dateutil/dateutil); dateutil is not bundled or needed.

## Tests

`cargo test` runs the tests in `tests/` (dates, rule parsing, and expansion) and the CLI tests in `src/main.rs`. They cover every second Tuesday, the second Tuesday of the month, the last Friday of the month, the fourth Thursday of November, COUNT and UNTIL limits, the 31st skipping short months, February 29 yearly (including 2100), WKST effects on two-week intervals, BYSETPOS, BYWEEKNO, BYYEARDAY, sub-daily rules, EXDATE and RDATE, invalid rules, unsupported parts, a missing limit, and the CLI's output and exit codes. `tools/smoke.sh` runs the built `recur` binary and checks its output and exit codes. The tests use no network.

## Other Rust base libraries

- [rust-currency](https://github.com/coreyhaines31/rust-currency): looks up ISO 4217 currencies and their minor units, and rounds and formats an amount for a locale
- [rust-countries](https://github.com/coreyhaines31/rust-countries): normalizes country names and codes to ISO 3166 codes and lists states and provinces
- [rust-language-tags](https://github.com/coreyhaines31/rust-language-tags): parses and canonicalizes BCP 47 language tags and reports the language and script
- [rust-units](https://github.com/coreyhaines31/rust-units): converts and formats length, mass, volume, temperature, and data sizes
- [rust-holidays](https://github.com/coreyhaines31/rust-holidays): checks public holidays and business days for a country and adds a number of business days
- [rust-file-types](https://github.com/coreyhaines31/rust-file-types): identifies a file from its leading bytes and extension and returns the MIME type
- [rust-slugs](https://github.com/coreyhaines31/rust-slugs): turns a title into a URL slug, including accents and non-Latin scripts
- [rust-cron](https://github.com/coreyhaines31/rust-cron): parses a cron expression and returns the next run times
- [rust-test-data](https://github.com/coreyhaines31/rust-test-data): generates fake names, emails, addresses, and dates from a seed

## License

MIT. See [LICENSE](LICENSE). Copyright (c) 2026 Corey Haines.
