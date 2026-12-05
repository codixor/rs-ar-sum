#!/usr/bin/env bash
# Run from the checked-out release commit, with complete history.
set -euo pipefail
version=$(python3 - <<'PY'
import tomllib
with open("Cargo.toml", "rb") as f:
    package = tomllib.load(f)["package"]
if package["name"] != "rs-ar-sum":
    raise SystemExit("Unexpected package name")
print(package["version"])
PY
)
if [[ $GITHUB_EVENT_NAME != push || $GITHUB_REF != "refs/tags/v$version" ]]; then
  echo "Publication requires a push of the exact tag v$version" >&2
  exit 1
fi
# Fetch both refs again on retries and after checks. Peel annotated tags.
git fetch --quiet --no-tags origin \
  '+refs/heads/main:refs/remotes/origin/main' "+$GITHUB_REF:refs/verify/release"
head=$(git rev-parse HEAD)
if [[ $head != "$GITHUB_SHA" || $(git rev-parse 'refs/verify/release^{commit}') != "$head" ]]; then
  echo "The live tag and checkout must still match the triggering commit" >&2
  exit 1
fi
if ! git merge-base --is-ancestor "$head" refs/remotes/origin/main; then
  echo "The release commit must be on main" >&2
  exit 1
fi
