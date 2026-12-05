#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

status=0

report() {
  echo "$1:$2: $3"
  status=1
}

front_matter_value() {
  local file="$1"
  local key="$2"
  awk -v key="$key" '
    NR == 1 && $0 != "---" { exit }
    NR > 1 && $0 == "---" { exit }
    NR > 1 && index($0, key ":") == 1 {
      value = substr($0, length(key) + 2)
      sub(/^[ \t]+/, "", value)
      sub(/[ \t]+$/, "", value)
      gsub(/^["'\'']|["'\'']$/, "", value)
      print value
      exit
    }
  ' "$file"
}

while IFS= read -r -d '' file; do
  folder="$(basename "$(dirname "$file")")"
  if [[ "$(head -n 1 "$file")" != '---' ]]; then
    report "$file" 1 "missing the front-matter that opens with ---"
    continue
  fi
  name="$(front_matter_value "$file" name)"
  description="$(front_matter_value "$file" description)"
  if [[ "$name" != "$folder" ]]; then
    report "$file" 1 "front-matter name \"$name\" differs from its folder \"$folder\""
  fi
  if [[ -z "$description" ]]; then
    report "$file" 1 "front-matter description is missing or empty"
  fi
done < <(find adapters/*/skills .claude/skills -mindepth 2 -maxdepth 2 -name SKILL.md -print0 2>/dev/null)

exit "$status"
