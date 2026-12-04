#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

allowed='@ts-expect-error|eslint-disable|@license|SPDX-License-Identifier|@summary|@slot|@csspart|@cssprop|@fires|noqa:'

status=0

report() {
  echo "$1:$2: comment outside the \"no comments in code\" exceptions"
  echo "    $3"
  status=1
}

scan_leading() {
  local file="$1"
  local markerRegex="$2"
  local docRegex="$3"
  local reportName="${4:-$1}"
  local lineno=0
  while IFS= read -r line; do
    lineno=$((lineno + 1))
    local trimmed="${line#"${line%%[![:space:]]*}"}"
    [[ -z "$trimmed" ]] && continue
    [[ -n "$docRegex" && "$trimmed" =~ $docRegex ]] && continue
    if [[ "$trimmed" =~ $markerRegex ]]; then
      [[ "$trimmed" =~ $allowed ]] && continue
      report "$reportName" "$lineno" "$line"
    fi
  done < "$file"
}

scan_trailing() {
  local file="$1"
  local marker="$2"
  local extraAllowRegex="${3:-}"
  local reportName="${4:-$1}"
  local lineno=0
  while IFS= read -r line; do
    lineno=$((lineno + 1))
    [[ -n "$extraAllowRegex" && "$line" =~ $extraAllowRegex ]] && continue
    local withoutUrls="${line//http:\/\//http_}"
    withoutUrls="${withoutUrls//https:\/\//https_}"
    [[ "$withoutUrls" != *"$marker"* ]] && continue
    local before="${withoutUrls%%"$marker"*}"
    local trimmedBefore="${before#"${before%%[![:space:]]*}"}"
    [[ -z "$trimmedBefore" ]] && continue
    [[ "$before" == *'"'* || "$before" == *"'"* || "$before" == *'`'* ]] && continue
    local after="${line#*"$marker"}"
    local trimmedAfter="${after#"${after%%[![:space:]]*}"}"
    [[ "$trimmedAfter" =~ $allowed ]] && continue
    report "$reportName" "$lineno" "$line"
  done < "$file"
}

while IFS= read -r -d '' file; do
  scan_leading "$file" '^(//|/\*)' '^(///|//!)'
  scan_trailing "$file" "//"
done < <(find src tests -name '*.rs' -print0 2>/dev/null)
[[ -f build.rs ]] && { scan_leading build.rs '^(//|/\*)' '^(///|//!)'; scan_trailing build.rs "//"; }

while IFS= read -r -d '' file; do
  scan_leading "$file" '^(//|/\*)' ''
  scan_trailing "$file" "//"
  scan_trailing "$file" "/*"
done < <(find web/src -type f -name '*.css' -print0)

scan_leading Makefile '^#' '^(##|#!)'
scan_trailing Makefile "#" '^[A-Za-z0-9_.-]+:.*##'

while IFS= read -r -d '' file; do
  scan_leading "$file" '^#' '^#!'
  scan_trailing "$file" "#"
done < <(find . -maxdepth 4 -name '*.sh' -not -path './target/*' -not -path './web/node_modules/*' -not -path './web/dist/*' -print0)

while IFS= read -r -d '' file; do
  sanitizedFile="$(mktemp)"
  python3 "$(dirname "$0")/blank-python-strings.py" "$file" > "$sanitizedFile"
  scan_leading "$sanitizedFile" '^#' '^#!' "$file"
  scan_trailing "$sanitizedFile" "#" '' "$file"
  rm -f "$sanitizedFile"
done < <(find tools -maxdepth 1 -name '*.py' -print0)

exit "$status"
