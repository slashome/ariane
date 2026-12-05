#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

status=0

while IFS= read -r -d '' file; do
  firstLine="$(head -n 1 "$file")"
  if [[ "$firstLine" != '//!'* ]]; then
    echo "$file:1: missing the //! doc header the file must start with"
    echo "    $firstLine"
    status=1
  fi
done < <(find src tests -name '*.rs' -print0 2>/dev/null)

exit "$status"
