#!/usr/bin/env bash
# Shows why a build or test run failed as an annotation, so that the workflow
# run's page says it without anyone opening the log.
#
#   scripts/ci-annotate.sh LOG
set -euo pipefail

log=$1
[ -f "$log" ] || exit 0
# Compiler errors, failed tests with what they said, and Make's last word.
found=$(tr -d '\r' <"$log" | grep -aE -A12 '^error|panicked at|FAILED|^make.*\*\*\*' | head -c 12000 || true)
[ -n "$found" ] || found=$(tr -d '\r' <"$log" | tail -n 40)
# An annotation is cut at 4 KB, and is one line with its breaks encoded.
while [ -n "$found" ]; do
	part=${found:0:3500}
	found=${found:3500}
	part=${part//'%'/'%25'}
	printf '::error::%s\n' "${part//$'\n'/'%0A'}"
done
