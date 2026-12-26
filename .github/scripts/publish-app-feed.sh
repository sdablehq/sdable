#!/bin/bash
# Publish only a verified, public, stable App release. A non-fast-forward
# push is a conflict, never a reason to overwrite a newer channel.
set -euo pipefail
tag=$1
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
version=${tag#v}
archive="Sdable_${version}_aarch64.app.tar.gz"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
gh api "repos/sdablehq/sdable/releases/tags/$tag" > "$dir/release.json"
jq -e --arg tag "$tag" '.tag_name == $tag and (.draft or .prerelease | not)' "$dir/release.json"
fetch_asset() {
  local name=$1 digest
  digest=$(jq -er --arg name "$name" '[.assets[] | select(.name == $name)] | select(length == 1) | .[0].digest' "$dir/release.json")
  curl --retry 4 --fail --silent --show-error --location --proto '=https' \
    "https://github.com/sdablehq/sdable/releases/download/$tag/$name" -o "$dir/$name"
  test "sha256:$(sha256sum "$dir/$name" | cut -d' ' -f1)" = "$digest"
}
fetch_asset latest.json
jq -e --arg v "$version" -f .github/scripts/update-index.jq "$dir/latest.json"
base64 -d config/app-updater-v1.pub > "$dir/public.key"
verify_target() {
  local target=$1 file=$2
  fetch_asset "$file"
  fetch_asset "$file.sig"
  base64 -d "$dir/$file.sig" > "$dir/signature"
  minisign -V -q -p "$dir/public.key" -m "$dir/$file" -x "$dir/signature"
  test "$(sed -n '3p' "$dir/signature" | cut -f2-)" = "$(printf 'file:%s\tversion:%s' "$file" "$version")"
  jq -e --arg target "$target" --arg sig "$(cat "$dir/$file.sig")" \
    --arg url "https://github.com/sdablehq/sdable/releases/download/$tag/$file" \
    '.platforms[$target] == {url:$url,signature:$sig}' "$dir/latest.json"
}
verify_target darwin-aarch64 "$archive"
if jq -e '.platforms | has("windows-x86_64")' "$dir/latest.json" >/dev/null; then
  verify_target windows-x86_64 "Sdable_${version}_x64-setup.exe"
fi

parent=()
if [[ -n "$(git ls-remote origin refs/heads/app-updates)" ]]; then
  git fetch --no-tags origin refs/heads/app-updates
  old=$(git rev-parse FETCH_HEAD)
  git show "$old:latest.json" > "$dir/previous.json"
  jq -e --slurpfile old "$dir/previous.json" '((($old[0].platforms | keys) - (.platforms | keys)) | length) == 0' "$dir/latest.json"
  previous=$(jq -er .version "$dir/previous.json")
  if [[ "$previous" == "$version" ]]; then
    cmp "$dir/previous.json" "$dir/latest.json"
    exit 0
  fi
  test "$(printf '%s\n' "$previous" "$version" | sort -V | tail -1)" = "$version"
  parent=(-p "$old")
fi
blob=$(git hash-object -w "$dir/latest.json")
tree=$(printf '100644 blob %s\tlatest.json\n' "$blob" | git mktree)
commit=$(git -c user.name=github-actions -c user.email=41898282+github-actions[bot]@users.noreply.github.com \
  commit-tree "$tree" "${parent[@]}" -m "Publish Sdable $tag")
git push origin "$commit:refs/heads/app-updates"
