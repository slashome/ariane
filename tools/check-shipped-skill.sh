#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

skillDir=adapters/claude/skills/ariane
skillFile="$skillDir/SKILL.md"
maxChars=10000

status=0

report() {
  echo "$1:$2: $3"
  echo "    $4"
  status=1
}

while IFS= read -r -d '' file; do
  lineno=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    lineno=$((lineno + 1))
    lower="$(printf '%s' "$line" | tr '[:upper:]' '[:lower:]')"
    if [[ "$lower" =~ (^|[^a-z0-9_])adr- || "$lower" == *docs/adr* ]]; then
      report "$file" "$lineno" "the shipped skill mentions an ADR, which its reader cannot open" "$line"
    fi
    if [[ "$line" == *'](../'* ]]; then
      report "$file" "$lineno" "the shipped skill links outside its folder, which does not exist where it is installed" "$line"
    fi
  done < "$file"
done < <(find "$skillDir" -type f -print0)

chars="$(LC_ALL=en_US.UTF-8 wc -m < "$skillFile" | tr -d ' ')"
if (( chars > maxChars )); then
  echo "$skillFile: $chars characters, over the budget of $maxChars"
  echo "    move detail into $skillDir/references/ and point to it from SKILL.md"
  status=1
fi

exit "$status"
