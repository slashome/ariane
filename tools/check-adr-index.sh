#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

adrDir=docs/adr
index="$adrDir/README.md"
statusRegex='^- \*\*Status:\*\* (Proposed|Accepted|Superseded|Deprecated)([ ,]|$)'
requiredHeadings='## Context|## Decision|## Consequences|## Alternatives considered|## Revisit if'

status=0

report() {
  echo "$1:$2: $3"
  [[ -n "${4:-}" ]] && echo "    $4"
  status=1
}

indexedPaths="$(grep -oE '^\| \[[0-9]{4}\]\([^)]+\)' "$index" | sed -E 's/^\| \[[0-9]{4}\]\(([^)]+)\)$/\1/')"

lineno=0
while IFS= read -r line; do
  lineno=$((lineno + 1))
  [[ "$line" =~ ^\|\ \[([0-9]{4})\]\(([^\)]+)\) ]] || continue
  number="${BASH_REMATCH[1]}"
  path="${BASH_REMATCH[2]}"
  if [[ ! -f "$adrDir/$path" ]]; then
    report "$index" "$lineno" "the row points to a file that does not exist" "$line"
  elif [[ "$(basename "$path")" != "$number"-* ]]; then
    report "$index" "$lineno" "the row number $number does not match its file" "$line"
  fi
done < "$index"

duplicates="$(find "$adrDir" -maxdepth 2 -name '[0-9][0-9][0-9][0-9]-*.md' -exec basename {} \; | cut -c1-4 | sort | uniq -d)"
for number in $duplicates; do
  echo "$adrDir: number $number is used by more than one ADR"
  status=1
done

while IFS= read -r -d '' file; do
  relative="${file#"$adrDir"/}"
  [[ "$relative" == 0000-template.md ]] && continue
  if ! grep -qxF "$relative" <<< "$indexedPaths"; then
    report "$file" 1 "the ADR has no row in $index"
  fi
  if ! grep -qE "$statusRegex" "$file"; then
    report "$file" 1 "missing a Status line with Proposed, Accepted, Superseded or Deprecated"
  fi
  headings="$(grep -E '^## ' "$file" | sed -E 's/[[:space:]]+$//' | paste -sd '|' -)"
  if [[ "$headings" != "$requiredHeadings" ]]; then
    report "$file" 1 "the sections must be exactly: ${requiredHeadings//|/, }" "found: ${headings//|/, }"
  fi
done < <(find "$adrDir" -maxdepth 2 -name '[0-9][0-9][0-9][0-9]-*.md' -print0)

exit "$status"
