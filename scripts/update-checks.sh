#!/usr/bin/env bash
# Appends one line to the history of the update checks (ADR 0177): the time and the downloads of
# `freemapper-update.json` over all releases so far. GitHub keeps only the total, no history. An
# installation fetches the manifest at most once a day, so the growth per day is about the number
# of installations in use.
#
#   scripts/update-checks.sh <history.csv> [owner/repo]
set -euo pipefail

history=$1
repo=${2:-HenryJobst/freemapper}

total=$(gh api --paginate "repos/$repo/releases" --jq '
  [.[].assets[]
   | select(.name == "freemapper-update.json")
   | .download_count]
  | add // 0' | paste -sd+ - | bc)

[ -e "$history" ] || echo 'time,update_checks_total' >"$history"
printf '%s,%s\n' "$(date -u +%Y-%m-%dT%H:%MZ)" "$total" >>"$history"
