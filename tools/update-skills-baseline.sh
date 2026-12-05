#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

baseline=tools/skillevaluator-baseline.yaml
skillspectorVersion=2.13.6
wheel="https://github.com/NVIDIA/SkillSpector/releases/download/v$skillspectorVersion/skillspector-$skillspectorVersion-py3-none-any.whl"
reason='SKILL.md tells the user to install the hook by merging adapters/claude/hooks.json into ~/.claude/settings.json. Accepted until `ariane install` writes it (slashome/ariane#R016). The fingerprint binds this exact SKILL.md: regenerate it with `make skills-baseline` after any edit, and check that it still holds this one AS1 finding only.'

generated="$(mktemp)"
trap 'rm -f "$generated"' EXIT

UV_PYTHON='>=3.12,<3.14' uvx --quiet --from "$wheel" skillspector baseline \
  adapters/claude/skills/ariane --no-llm --reason "$reason" --output "$generated"
grep -v '^#' "$generated" > "$baseline"
cat "$baseline"
