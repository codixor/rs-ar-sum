#!/usr/bin/env bash
# Exercise the real release guard in an isolated local Git repository.
set -euo pipefail
guard="$(cd "$(dirname "$0")" && pwd)/release-tag.sh"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cd "$tmp"
git init -q -b main
git config user.email test@example.invalid
git config user.name Test
git remote add origin .
printf '[package]\nname="rs-ar-sum"\nversion="1.2.3"\n' > Cargo.toml
git add Cargo.toml
git commit -qm release
export GITHUB_EVENT_NAME=push GITHUB_REF=refs/tags/v1.2.3 GITHUB_SHA
GITHUB_SHA=$(git rev-parse HEAD)
reject() {
  if bash "$guard"; then
    echo "Unexpected release approval for $1" >&2
    exit 1
  fi
}
git tag -a v1.2.3 -m release
bash "$guard"
GITHUB_REF=refs/heads/main reject main
GITHUB_REF=refs/heads/v1.2.3 reject branch
GITHUB_EVENT_NAME=pull_request reject pull-request
git tag v1.2.30
GITHUB_REF=refs/tags/v1.2.30 reject mismatch
git tag -d v1.2.3
reject deleted
git tag v1.2.3
bash "$guard"
git switch -q -c unmerged
git commit -qm unmerged --allow-empty
git tag -f v1.2.3
GITHUB_SHA=$(git rev-parse HEAD)
reject unmerged
git switch -q main
GITHUB_SHA=$(git rev-parse HEAD)
reject moved
