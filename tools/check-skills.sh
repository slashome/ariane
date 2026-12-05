#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

baseline=tools/skillevaluator-baseline.yaml
policy=tools/skillevaluator-policy.yaml
requirements=tools/skillevaluator-requirements.txt
pinned="$(sed -n 's/^skillevaluator==//p' "$requirements")"

if ! command -v skillevaluator >/dev/null 2>&1; then
  echo "skillevaluator is not installed. With Python >=3.12,<3.15 (3.13 recommended):"
  echo "    python3.13 -m pip install -r $requirements"
  echo "Under Python 3.15, pip installs an empty 0.0.0a0 placeholder instead."
  exit 1
fi

installed="$(skillevaluator --version | awk '{print $NF}')"
if [[ "$installed" != "$pinned" ]]; then
  echo "skillevaluator $installed is installed, the CI runs $pinned:"
  echo "    python3.13 -m pip install -r $requirements"
  exit 1
fi

reports="$(mktemp -d)"
trap 'rm -rf "$reports"' EXIT

status=0
for skill in adapters/*/skills/*/ .claude/skills/*/; do
  [[ -f "$skill/SKILL.md" ]] || continue
  skill="${skill%/}"
  echo "== $skill"
  if ! skillevaluator tier1 "$skill" --no-llm --skillspector-baseline "$baseline" --policy "$policy" \
    --output-dir "$reports/$(echo "$skill" | tr '/' '_')" --report cli; then
    echo "$skill: SkillEvaluator tier 1 failed"
    status=1
  fi
done

exit "$status"
