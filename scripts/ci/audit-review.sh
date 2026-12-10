#!/usr/bin/env bash
# Fails when a cargo audit config ignores an advisory without a `# review-by: YYYY-MM-DD` line, or after that date.
# Usage: audit-review.sh <audit.toml>...
set -euo pipefail
today=$(date +%F)
failed=0
for file in "$@"; do
    [[ -f $file ]] || continue
    grep -Eq '^ignore *= *\[ *($|")' "$file" || continue
    date=$(sed -nE 's/^# review-by: ([0-9]{4}-[0-9]{2}-[0-9]{2})$/\1/p' "$file" | head -n 1)
    if [[ -z $date ]]; then
        echo "$file ignores an advisory without a '# review-by: YYYY-MM-DD' line"
        failed=1
    elif [[ $today > $date ]]; then
        echo "$file: the ignored advisories were due for review on $date: bump the crate and remove them, or set a new date with the reason"
        failed=1
    fi
done
exit "$failed"
