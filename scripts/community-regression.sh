#!/usr/bin/env bash
# Phase 14.G: run port cases and report which ones changed outcome.
#
# usage: community-regression.sh <ummp-binary> <cases-file> <base-dir> <summary.md> [failures.txt]
#
# cases-file: one case per line, fields separated by "|" (blank lines and # lines are ignored):
#   name | input (relative to base-dir) | ummp port arguments | expect (ok|refuse)
# `ok` means `ummp port` exits 0; `refuse` means it exits 1..5 (a clean refusal, not a crash).
# Exit code: 0 when every case matches, 1 when at least one does not.
set -u

bin=${1:?ummp binary}
cases=${2:?cases file}
base=${3:?base directory}
summary=${4:?summary file}
failures=${5:-/dev/null}

work=$(mktemp -d)
: >"$failures"
{
  echo "| case | expected | result | exit |"
  echo "|---|---|---|---|"
} >"$summary"

bad=0
while IFS='|' read -r name input args expect; do
  name=$(echo "$name" | xargs)
  case "$name" in "" | \#*) continue ;; esac
  input=$(echo "$input" | xargs)
  expect=$(echo "$expect" | xargs)
  # shellcheck disable=SC2086 # $args is a list of options on purpose
  "$bin" port "$base/$input" $args --output "$work/$name" >"$work/$name.out" 2>&1
  code=$?
  case "$expect:$code" in
    ok:0) result=pass ;;
    refuse:[1-5]) result=pass ;;
    *) result=FAIL ;;
  esac
  if [ "$result" = FAIL ]; then
    bad=$((bad + 1))
    echo "$name" >>"$failures"
  fi
  echo "| $name | $expect | $result | $code |" >>"$summary"
done <"$cases"

echo >>"$summary"
echo "$bad case(s) changed outcome." >>"$summary"
[ "$bad" -eq 0 ]
