#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

readonly node="slashome/ariane"

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "usage: make release VERSION=x.y.z"
  exit 1
fi
readonly version
readonly tag="v$version"
readonly branch="release/$tag"

say() {
  printf '\n\033[1m%s\033[0m\n' "$1"
}

confirm() {
  local answer
  read -r -p "$1 [y/N] " answer < /dev/tty
  [[ "$answer" == y || "$answer" == Y ]]
}

develop_version() {
  git show origin/develop:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1
}

latest_tag() {
  git tag --list 'v[0-9]*.[0-9]*.[0-9]*' | sort -V | tail -n 1
}

is_next_step() {
  local major minor patch
  IFS=. read -r major minor patch <<< "$1"
  [[ "$2" == "$((major + 1)).0.0" || "$2" == "$major.$((minor + 1)).0" || "$2" == "$major.$minor.$((patch + 1))" ]]
}

planned_work() {
  ariane release changelog "$node" "${version%.*}" 2> /dev/null || echo "Nothing recorded in Ariane for release ${version%.*}."
}

merged_pull_requests() {
  local previous
  previous="$(latest_tag)"
  git log --first-parent --format='- %s' "${previous:+$previous..}origin/develop"
}

draft_with_claude() {
  local prompt
  prompt="$(cat scripts/changelog-prompt.md)"
  prompt="${prompt//\{\{VERSION\}\}/$version}"
  prompt="${prompt//\{\{PLANNED\}\}/$(planned_work)}"
  prompt="${prompt//\{\{PULL_REQUESTS\}\}/$(merged_pull_requests)}"
  echo "Claude is writing the section…" > /dev/tty
  printf '%s' "$prompt" | claude -p --tools ""
}

edit_text() {
  local scratch file
  scratch="$(mktemp -t "changelog-$version")"
  file="$scratch.md"
  printf '%s\n' "$1" > "$file"
  "${EDITOR:-vi}" "$file" < /dev/tty > /dev/tty
  cat "$file"
  rm -f "$scratch" "$file"
}

write_changelog() {
  local section choice
  if confirm "Write the CHANGELOG.md section with Claude, from the Ariane release ${version%.*} and the merged pull requests?"; then
    section="$(draft_with_claude)"
    while true; do
      say "Proposed section of CHANGELOG.md:"
      printf '%s\n' "$section"
      read -r -p "[a]ccept, [e]dit, [r]egenerate? " choice < /dev/tty
      case "$choice" in
        a | A) break ;;
        e | E) section="$(edit_text "$section")"; break ;;
        r | R) section="$(draft_with_claude)" ;;
      esac
    done
  else
    section="$(edit_text "## $version"$'\n\n'"$(planned_work)")"
  fi
  if [[ ! -f CHANGELOG.md ]]; then
    printf '# What'"'"'s new\n\n' > CHANGELOG.md
  fi
  { head -n 2 CHANGELOG.md; printf '%s\n\n' "$section"; tail -n +3 CHANGELOG.md; } > CHANGELOG.md.next
  mv CHANGELOG.md.next CHANGELOG.md
}

open_pull_request() {
  gh pr list --head "$branch" --base develop --state open --json number --jq '.[0].number // empty'
}

report_published() {
  say "$tag is tagged: the Release workflow builds and publishes it."
  local run
  run="$(gh run list --workflow release.yml --branch "$tag" --limit 1 --json databaseId,status,conclusion,url \
    --jq '.[0] | "\(.databaseId) \(.status) \(.conclusion) \(.url)"')"
  if [[ -z "$run" ]]; then
    echo "No Release run found for $tag yet: GitHub may still be starting it. Run this again in a minute."
    return
  fi
  local id status conclusion url
  read -r id status conclusion url <<< "$run"
  echo "Release run: $status${conclusion:+ ($conclusion)} — $url"
  if [[ "$status" != completed ]]; then
    if confirm "Watch the run until it ends?"; then
      gh run watch "$id" --exit-status || true
      next=continue; return
    fi
  elif [[ "$conclusion" == success ]]; then
    gh release view "$tag" --json url --jq '"Published: \(.url)"' 2>/dev/null || true
  elif confirm "The run failed. Rerun its failed jobs?"; then
    gh run rerun "$id" --failed
    next=continue; return
  fi
  return
}

tag_develop() {
  local commit
  commit="$(git rev-parse --short origin/develop)"
  say "develop is at $version ($commit) and $tag does not exist yet."
  echo "Next: tag $commit as $tag and push the tag, which starts the build and the publication to the Homebrew tap."
  confirm "Tag and publish $tag?" || return
  git tag "$tag" origin/develop
  git push origin "$tag"
  next=continue; return
}

advance_pull_request() {
  local number="$1" url checks
  url="$(gh pr view "$number" --json url --jq .url)"
  checks=0
  gh pr checks "$number" --required > /dev/null 2>&1 || checks=$?
  case "$checks" in
    8)
      say "The release pull request is open and its checks are still running: $url"
      confirm "Wait for the checks?" || return
      gh pr checks "$number" --required --watch > /dev/null || true
      next=continue; return
      ;;
    0) ;;
    *)
      say "The release pull request has failing checks: $url"
      gh pr checks "$number" --required || true
      echo "Fix them on $branch, then run this again."
      exit 1
      ;;
  esac
  local merge_state
  merge_state="$(gh pr view "$number" --json mergeStateStatus --jq .mergeStateStatus)"
  if [[ "$merge_state" == DIRTY ]]; then
    say "The release pull request conflicts with develop: $url"
    echo "Resolve the conflict on $branch, then run this again."
    exit 1
  fi
  say "The release pull request is green: $url"
  echo "Next: squash-merge it into develop and delete $branch."
  confirm "Merge it?" || return
  gh pr merge "$number" --squash --delete-branch
  next=continue; return
}

propose_pull_request() {
  say "$branch exists on GitHub but has no open pull request."
  confirm "Open its pull request into develop?" || return
  create_pull_request
  next=continue; return
}

create_pull_request() {
  gh pr create --base develop --head "$branch" --title "Release $tag" \
    --body "Bump the version to $version. Run \`make release VERSION=$version\` again to merge it and publish."
}

start_release() {
  local current="$1" here previous
  previous="$(latest_tag)"
  previous="${previous#v}"
  if ! is_next_step "${previous:-$current}" "$version"; then
    say "The last published version is ${previous:-none, and develop is at $current}: $version is not the next patch, minor or major step."
    exit 1
  fi
  if [[ -n "$(git status --porcelain)" ]]; then
    say "The working tree is not clean: commit or stash first, then run this again."
    exit 1
  fi
  say "develop is at $current, and nothing has been started for $version."
  echo "Next: create $branch from develop, set the version to $version in Cargo.toml and Cargo.lock, write its section of CHANGELOG.md, push it and open its pull request."
  confirm "Start the release of $version?" || return
  here="$(git branch --show-current)"
  git switch -c "$branch" origin/develop --no-track
  sed -i '' "s/^version = \".*\"$/version = \"$version\"/" Cargo.toml
  cargo update --workspace --offline
  write_changelog
  git add Cargo.toml Cargo.lock CHANGELOG.md
  git commit -m "chore(release): $tag"
  git push -u origin "$branch"
  create_pull_request
  git switch "${here:-develop}"
  next=continue; return
}

advance() {
  git fetch --quiet --tags origin
  if git ls-remote --exit-code --tags origin "refs/tags/$tag" > /dev/null; then
    report_published
    return
  fi
  local current
  current="$(develop_version)"
  if [[ "$current" == "$version" ]]; then
    tag_develop
    return
  fi
  local number
  number="$(open_pull_request)"
  if [[ -n "$number" ]]; then
    advance_pull_request "$number"
    return
  fi
  if git ls-remote --exit-code --heads origin "$branch" > /dev/null; then
    propose_pull_request
    return
  fi
  start_release "$current"
}

while true; do
  next=done
  advance
  [[ "$next" == continue ]] || break
done
