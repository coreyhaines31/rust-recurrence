#!/bin/sh
# CLI smoke test for recur. Usage: tools/smoke.sh [path/to/recur]
# Defaults to target/release/recur; run `cargo build --release` first.
set -eu

recur=${1:-target/release/recur}
failures=0

fail() {
    echo "FAIL: $*" >&2
    failures=$((failures + 1))
}

# check NAME EXPECTED_EXIT EXPECTED_STDOUT -- ARGS...
check() {
    name=$1 want_code=$2 want_out=$3
    shift 4
    set +e
    got_out=$("$recur" "$@" 2>/tmp/recur-smoke-stderr)
    got_code=$?
    set -e
    [ "$got_code" = "$want_code" ] || fail "$name: exit $got_code, want $want_code"
    [ "$got_out" = "$want_out" ] || fail "$name: stdout
$got_out
want
$want_out"
}

"$recur" --help > /dev/null || fail "--help exits non-zero"
"$recur" --help | grep -q 'Usage:' || fail "--help has no Usage:"
check "version" 0 "recur 0.1.0" -- --version

check "every second Tuesday" 0 "2026-01-06
2026-01-20
2026-02-03
2026-02-17
2026-03-03" -- "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU" --start 2026-01-06 --count 5

check "last Friday as JSON" 0 '{"rule":"FREQ=MONTHLY;BYDAY=-1FR","start":"2026-01-01","count":12,"occurrences":["2026-01-30","2026-02-27","2026-03-27","2026-04-24","2026-05-29","2026-06-26","2026-07-31","2026-08-28","2026-09-25","2026-10-30","2026-11-27","2026-12-25"]}' \
    -- "FREQ=MONTHLY;BYDAY=-1FR" --start 2026-01-01 --until 2026-12-31 --json

check "times of day" 0 "2026-01-01T09:30:00
2026-01-01T17:30:00
2026-01-02T09:30:00" -- "RRULE:FREQ=DAILY;BYHOUR=9,17;BYMINUTE=30" --start 2026-01-01T00:00:00 --count 3

check "fourth Thursday of November" 0 '{"rule":"FREQ=YEARLY;BYMONTH=11;BYDAY=4TH","start":"2026-01-01","count":3,"occurrences":["2026-11-26","2027-11-25","2028-11-23"]}' \
    -- "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH" --start 2026-01-01 --count 3 --json

check "EXDATE and RDATE" 0 "2026-01-01
2026-01-04
2026-01-10" -- "RRULE:FREQ=DAILY;COUNT=4" --start 2026-01-01 --exdate 2026-01-02,2026-01-03 --rdate 2026-01-10

check "no limit" 2 "" -- "FREQ=WEEKLY;BYDAY=TU" --start 2026-01-06
[ "$(cat /tmp/recur-smoke-stderr)" = "recur: the rule has no COUNT or UNTIL, so give a maximum count or an end date
Try 'recur --help' for usage." ] || fail "no limit: wrong stderr"

check "unsupported part as JSON" 2 '{"error":{"kind":"unsupported","message":"BYEASTER is a non-standard extension and is not supported"}}' \
    -- "FREQ=DAILY;BYEASTER=0" --start 2026-01-06 --count 2 --json

check "bad count" 2 "" -- "FREQ=DAILY" --start 2026-01-06 --count zero
check "unknown option" 2 "" -- "FREQ=DAILY" --start 2026-01-06 --count 2 --bogus
check "start with Z" 2 "" -- "FREQ=DAILY" --start 2026-01-06T09:00:00Z --count 2

rm -f /tmp/recur-smoke-stderr
if [ "$failures" -ne 0 ]; then
    echo "$failures smoke check(s) failed" >&2
    exit 1
fi
echo "smoke test passed"
