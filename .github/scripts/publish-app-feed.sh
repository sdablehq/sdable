#!/bin/bash
# Publish only a verified, public, stable App release. A non-fast-forward
# push is a conflict, never a reason to overwrite a newer channel.
set -euo pipefail
tag=$1
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
version=${tag#v}
archive="Sdable_${version}_aarch64.app.tar.gz"
dir=$(mktemp -d)
gh api "repos/sdablehq/sdable/releases/tags/$tag" > "$dir/release.json"
jq -e --arg tag "$tag" '.tag_name == $tag and (.draft or .prerelease | not)' "$dir/release.json"
for name in latest.json "$archive" "$archive.sig"; do
  digest=$(jq -er --arg name "$name" '.assets[] | select(.name == $name) | .digest' "$dir/release.json")
  curl --retry 4 --fail --silent --show-error --location --proto '=https' \
    "https://github.com/sdablehq/sdable/releases/download/$tag/$name" -o "$dir/$name"
  test "sha256:$(sha256sum "$dir/$name" | cut -d' ' -f1)" = "$digest"
done
base64 -d config/app-updater-v1.pub > "$dir/public.key"
base64 -d "$dir/$archive.sig" > "$dir/signature"
minisign -V -q -p "$dir/public.key" -m "$dir/$archive" -x "$dir/signature"
test "$(sed -n '3p' "$dir/signature" | cut -f3)" = "version:$version"
jq -e --arg v "$version" --arg sig "$(cat "$dir/$archive.sig")" \
  --arg url "https://github.com/sdablehq/sdable/releases/download/$tag/$archive" \
  '.version == $v and .platforms == {"darwin-aarch64": {url:$url,signature:$sig}}' "$dir/latest.json"

parent=()
if [[ -n "$(git ls-remote origin refs/heads/app-updates)" ]]; then
  git fetch --no-tags origin refs/heads/app-updates
  old=$(git rev-parse FETCH_HEAD)
  git show "$old:latest.json" > "$dir/previous.json"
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
