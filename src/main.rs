//! The `recur` command: list the occurrences of an RRULE from the command line.

use std::io::Write;
use std::process::ExitCode;

use recurrence::{occurrences, parse, parse_date_time, DateTime, Error, ErrorKind, Options};

/// The version `recur --version` prints.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The text `recur --help` prints. It has no trailing newline.
const USAGE: &str = r#"recur: list the dates of an iCalendar (RFC 5545) recurrence rule

Usage:
  recur RULE --start DATE [--count N] [--until DATE] [options]

RULE is an RRULE value, with or without "RRULE:", such as
"FREQ=WEEKLY;INTERVAL=2;BYDAY=TU". DATE is 2026-01-06, 20260106,
2026-01-06T09:30:00 or 20260106T093000, in local time (no time zones).

Options:
  --start DATE      the first date (DTSTART); required
  --count N         list at most N dates (1 to 100000)
  --until DATE      list nothing after DATE (a date includes the whole day)
  --after DATE      list only dates strictly after DATE
  --exdate DATES    leave out these dates (EXDATE); comma list, repeatable
  --rdate DATES     add these dates (RDATE); comma list, repeatable
  --json            print JSON instead of one date per line
  -h, --help        print this help
  --version         print the version

The rule needs COUNT or UNTIL, or the command needs --count or --until,
so a rule cannot run forever.

Exit status: 0 on success, 2 on a bad rule, date or option.

Examples:
  recur "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU" --start 2026-01-06 --count 5
  recur "FREQ=MONTHLY;BYDAY=-1FR" --start 2026-01-01 --until 2026-12-31
  recur "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH" --start 2026-01-01 --count 3 --json"#;

/// What one run prints and the exit status it returns.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    code: u8,
    stdout: String,
    stderr: String,
}

#[derive(Default)]
struct Args {
    rule: Option<String>,
    start: Option<String>,
    count: Option<u64>,
    until: Option<String>,
    after: Option<String>,
    exdates: Vec<String>,
    rdates: Vec<String>,
    json: bool,
    help: bool,
    version: bool,
}

/// Appends `s` as a JSON string, with quotes and escapes.
fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The CLI's own errors are `Invalid`, like a bad rule.
fn usage_error(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, message)
}

fn split_dates(value: &str) -> impl Iterator<Item = String> + '_ {
    value.split(',').map(|d| d.trim().to_string())
}

fn parse_args(args: &[String]) -> Result<Args, Error> {
    let mut a = Args::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if arg.starts_with("--") => (n, Some(v)),
            _ => (arg.as_str(), None),
        };
        match name {
            "-h" | "--help" => a.help = true,
            "--version" => a.version = true,
            "--json" => a.json = true,
            "--start" | "--count" | "--until" | "--after" | "--exdate" | "--rdate" => {
                let Some(value) = inline.or_else(|| rest.next().map(String::as_str)) else {
                    return Err(usage_error(format!("{name} needs a value")));
                };
                match name {
                    "--start" => a.start = Some(value.to_string()),
                    "--count" => match value.parse::<u64>() {
                        Ok(n) if n > 0 => a.count = Some(n),
                        _ => {
                            return Err(usage_error(format!(
                                "--count must be a whole number of 1 or more, not \"{value}\""
                            )))
                        }
                    },
                    "--until" => a.until = Some(value.to_string()),
                    "--after" => a.after = Some(value.to_string()),
                    "--exdate" => a.exdates.extend(split_dates(value)),
                    _ => a.rdates.extend(split_dates(value)),
                }
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                return Err(usage_error(format!("unknown option {arg}")));
            }
            _ if a.rule.is_some() => {
                return Err(usage_error(format!(
                    "expected one RULE, but got another: \"{arg}\" (quote the rule)"
                )));
            }
            _ => a.rule = Some(arg.clone()),
        }
    }
    Ok(a)
}

fn local_date(text: &str, what: &str) -> Result<DateTime, Error> {
    let p = parse_date_time(text, what)?;
    if p.utc {
        return Err(Error::new(
            ErrorKind::Unsupported,
            format!(
                "{what}: time zones (including Z) are not supported in v1; give a local date or date-time"
            ),
        ));
    }
    Ok(p.value)
}

fn list_dates(a: &Args) -> Result<String, Error> {
    let Some(rule_text) = &a.rule else {
        return Err(usage_error(
            "missing RULE, such as \"FREQ=WEEKLY;BYDAY=TU\"",
        ));
    };
    let Some(start_text) = &a.start else {
        return Err(usage_error("missing --start DATE"));
    };
    let rule = parse(rule_text)?;
    let start = local_date(start_text, "--start")?;
    let mut opts = Options {
        max: a.count,
        ..Options::default()
    };
    if let Some(u) = &a.until {
        opts.end = Some(local_date(u, "--until")?);
    }
    if let Some(t) = &a.after {
        opts.after = Some(local_date(t, "--after")?);
    }
    for d in &a.exdates {
        opts.exdates.push(local_date(d, "--exdate")?);
    }
    for d in &a.rdates {
        opts.rdates.push(local_date(d, "--rdate")?);
    }
    let found = occurrences(&rule, start, &opts)?;
    let mut out = String::new();
    if a.json {
        out.push_str("{\"rule\":");
        push_json_str(&mut out, &rule.to_string());
        out.push_str(",\"start\":");
        push_json_str(&mut out, &start.to_string());
        out.push_str(&format!(",\"count\":{},\"occurrences\":[", found.len()));
        for (i, d) in found.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_json_str(&mut out, &d.to_string());
        }
        out.push_str("]}\n");
    } else {
        for d in &found {
            out.push_str(&format!("{d}\n"));
        }
    }
    Ok(out)
}

/// Runs `recur` with `args` (the arguments after the program name) and returns what it
/// prints. It does no I/O itself, so tests can call it directly.
fn run(args: &[String]) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let result = parse_args(args).and_then(|a| {
        if a.help {
            Ok(USAGE.to_string())
        } else if a.version {
            Ok(format!("recur {VERSION}\n"))
        } else {
            list_dates(&a)
        }
    });
    match result {
        Ok(stdout) => Outcome {
            code: 0,
            stdout,
            stderr: String::new(),
        },
        Err(e) if json => {
            let mut out = String::from("{\"error\":{\"kind\":");
            push_json_str(&mut out, e.kind.name());
            out.push_str(",\"message\":");
            push_json_str(&mut out, &e.message);
            out.push_str("}}\n");
            Outcome {
                code: 2,
                stdout: out,
                stderr: String::new(),
            }
        }
        Err(e) => Outcome {
            code: 2,
            stdout: String::new(),
            stderr: format!("recur: {}\nTry 'recur --help' for usage.\n", e.message),
        },
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let o = run(&args);
    let mut stdout = std::io::stdout().lock();
    if stdout
        .write_all(o.stdout.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return ExitCode::from(1);
    }
    if !o.stderr.is_empty() {
        let _ = std::io::stderr().write_all(o.stderr.as_bytes());
    }
    ExitCode::from(o.code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_args(args: &[&str]) -> Outcome {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        run(&args)
    }

    #[test]
    fn lists_every_second_tuesday_as_text() {
        let o = run_args(&[
            "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU",
            "--start",
            "2026-01-06",
            "--count",
            "5",
        ]);
        assert_eq!(o.code, 0);
        assert_eq!(
            o.stdout,
            "2026-01-06\n2026-01-20\n2026-02-03\n2026-02-17\n2026-03-03\n"
        );
        assert_eq!(o.stderr, "");
    }

    #[test]
    fn lists_the_last_friday_of_each_month_through_until_as_json() {
        let o = run_args(&[
            "FREQ=MONTHLY;BYDAY=-1FR",
            "--start=2026-01-01",
            "--until",
            "2026-03-31",
            "--json",
        ]);
        assert_eq!(o.code, 0);
        assert_eq!(
            o.stdout,
            "{\"rule\":\"FREQ=MONTHLY;BYDAY=-1FR\",\"start\":\"2026-01-01\",\"count\":3,\"occurrences\":[\"2026-01-30\",\"2026-02-27\",\"2026-03-27\"]}\n"
        );
    }

    #[test]
    fn applies_exdate_and_rdate() {
        let o = run_args(&[
            "RRULE:FREQ=DAILY;COUNT=4",
            "--start",
            "2026-01-01",
            "--exdate",
            "2026-01-02,2026-01-03",
            "--rdate",
            "2026-01-10",
        ]);
        assert_eq!(o.code, 0);
        assert_eq!(o.stdout, "2026-01-01\n2026-01-04\n2026-01-10\n");
    }

    #[test]
    fn help_and_version_exit_zero() {
        let h = run_args(&["--help"]);
        assert_eq!(h.code, 0);
        assert!(h.stdout.contains("Usage:") && h.stdout.contains("--json"));
        assert!(!h.stdout.ends_with('\n'));
        assert_eq!(run_args(&["-h"]).code, 0);
        assert_eq!(run_args(&["--version"]).stdout, "recur 0.1.0\n");
        // Help wins over version, and any bad option still fails.
        assert_eq!(run_args(&["--version", "--help"]).stdout, USAGE);
        assert_eq!(run_args(&["--help", "--bogus"]).code, 2);
    }

    #[test]
    fn bad_input_exits_2_with_a_message() {
        let missing_limit = run_args(&["FREQ=WEEKLY", "--start", "2026-01-06"]);
        assert_eq!(missing_limit.code, 2);
        assert_eq!(
            missing_limit.stderr,
            "recur: the rule has no COUNT or UNTIL, so give a maximum count or an end date\nTry 'recur --help' for usage.\n"
        );
        let bad: [&[&str]; 9] = [
            &["FREQ=WEEKLY;COUNT=2"],
            &["--start", "2026-01-06", "--count", "2"],
            &["FREQ=NEVER", "--start", "2026-01-06", "--count", "2"],
            &["FREQ=DAILY", "--start", "2026-01-06", "--count", "zero"],
            &["FREQ=DAILY", "--start", "2026-01-06", "--count"],
            &[
                "FREQ=DAILY",
                "--start",
                "2026-01-06",
                "--count",
                "2",
                "--bogus",
            ],
            &[
                "FREQ=DAILY",
                "--start",
                "2026-01-06T09:00:00Z",
                "--count",
                "2",
            ],
            &[
                "FREQ=DAILY",
                "FREQ=WEEKLY",
                "--start",
                "2026-01-06",
                "--count",
                "2",
            ],
            &["FREQ=DAILY", "--start", "2026-01-06", "--count", "0"],
        ];
        for args in bad {
            let o = run_args(args);
            assert_eq!(o.code, 2, "{args:?}");
            assert!(
                o.stdout.is_empty() && o.stderr.starts_with("recur: "),
                "{args:?}"
            );
        }
    }

    #[test]
    fn errors_are_json_with_json() {
        let o = run_args(&[
            "FREQ=DAILY;BYEASTER=0",
            "--start",
            "2026-01-06",
            "--count",
            "2",
            "--json",
        ]);
        assert_eq!(o.code, 2);
        assert_eq!(
            o.stdout,
            "{\"error\":{\"kind\":\"unsupported\",\"message\":\"BYEASTER is a non-standard extension and is not supported\"}}\n"
        );
        assert_eq!(o.stderr, "");
    }

    #[test]
    fn json_strings_are_escaped() {
        let mut out = String::new();
        push_json_str(&mut out, "a\"b\\c\nd\u{1}é");
        assert_eq!(out, "\"a\\\"b\\\\c\\nd\\u0001é\"");
    }
}
