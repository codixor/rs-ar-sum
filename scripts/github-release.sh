#!/usr/bin/env bash
set -euo pipefail
tag=$GITHUB_REF_NAME
version=${tag#v}
file="rs-ar-sum-$version.crate"
asset="target/$file"
test -s "$asset"
# Finish an interrupted upload without overwriting any existing release asset.
if ! gh release view "$tag" --json tagName >/dev/null; then
  flags=()
  if [[ ${version%%+*} == *-* ]]; then flags+=(--prerelease); fi
  bash scripts/release-tag.sh
  gh release create "$tag" --verify-tag --draft --generate-notes "${flags[@]}" \
    --title "rs-ar-sum $version" \
    --notes "[Install from crates.io](https://crates.io/crates/rs-ar-sum/$version)"
fi
release=$(gh release view "$tag" --json assets,isDraft,tagName)
jq -e --arg tag "$tag" '.tagName == $tag' <<<"$release" >/dev/null
if ! jq -e --arg file "$file" 'any(.assets[]; .name == $file)' <<<"$release" >/dev/null; then
  bash scripts/release-tag.sh
  gh release upload "$tag" "$asset"
fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
gh release download "$tag" --pattern "$file" --dir "$tmp"
cmp "$asset" "$tmp/$file"
if jq -e '.isDraft' <<<"$release" >/dev/null; then
  bash scripts/release-tag.sh
  gh release edit "$tag" --draft=false
fi
gh release view "$tag" --json isDraft,url | jq -er 'select(.isDraft == false) | .url'
