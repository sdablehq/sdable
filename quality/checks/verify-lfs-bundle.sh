#!/bin/bash
# Run on a disposable Apple Silicon guest. Requires only macOS utilities and the signed app.
set -euo pipefail
if [[ $# != 1 || ! -d "$1/Contents" ]]; then
  echo 'Usage: bash verify-lfs-bundle.sh /path/to/Sdable.app' >&2
  exit 2
fi
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
app=$(cd "$1" && pwd -P)
codesign --verify --deep --strict "$app"
sw_vers
uname -m
work=$(mktemp -d /private/tmp/sdable-lfs.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir "$work/home" "$work/moved app"
ditto "$app" "$work/installed.app"
mv "$work/installed.app" "$work/moved app/Sdable.app"
contents="$work/moved app/Sdable.app/Contents"
codesign --verify --deep --strict "$work/moved app/Sdable.app"
runtime="$contents/Resources/git"
core="$runtime/libexec/git-core"
cd "$work"
# Keep the host's Git, filter settings, credential helpers and repositories out of the test.
run() {
  env -i HOME="$work/home" PATH="$runtime/bin:$core:/usr/bin:/bin" \
    GIT_CONFIG_NOSYSTEM=1 GIT_EXEC_PATH="$core" GIT_TEMPLATE_DIR="$runtime/share/git-core/templates" \
    "$runtime/bin/git" "$@"
}
run --version
run lfs version
cat > home/.gitconfig <<'CONFIG'
[filter "lfs"]
    clean = git-lfs clean -- %f
    smudge = git-lfs smudge -- %f
    process = git-lfs filter-process
    required = true
CONFIG
cp home/.gitconfig before
run init -q --bare -b main remote.git
run init -q -b main repo
cd repo
run config user.name Fixture
run config user.email fixture@invalid.example
run remote add origin "file://$work/remote.git"
# Initialize this fixture like a project with Git LFS already installed.
# The Host first-use path is covered separately in the managed roundtrip.
run lfs install --local
run config lfs.repositoryformatversion 0
cp .git/config "$work/config"
dd if=/dev/urandom of="$work/original" bs=1048576 count=8 2>/dev/null
oid=$(shasum -a 256 "$work/original" | cut -d' ' -f1)
file='example file.bin'
printf '*.bin filter=lfs diff=lfs merge=lfs -text\n' > .gitattributes
cp "$work/original" "$file"
# Keep the unchanged LFS file older than the index. A racy-clean entry can
# require a filter even for "git add plain.txt" after the client is removed.
touch -t 200101010000 "$file"
run add .gitattributes "$file"
run commit -q -m fixture
head=$(run rev-parse HEAD)
printf 'version https://git-lfs.github.com/spec/v1\noid sha256:%s\nsize 8388608\n' "$oid" > "$work/expected"
run show "HEAD:$file" > "$work/pointer"
cmp "$work/expected" "$work/pointer"
obj="lfs/objects/${oid:0:2}/${oid:2:2}/$oid"
cmp "$work/original" ".git/$obj"
run worktree add --quiet --detach "$work/second tree" HEAD
cmp "$work/original" "$work/second tree/$file"
echo 'PASS signed Git LFS, pointer, local object and linked checkout'

# Stage a damaged runtime outside the bundle. macOS protects installed signed apps from edits.
ditto "$runtime" "$work/runtime"
runtime="$work/runtime"
core="$runtime/libexec/git-core"
mv "$core/git-lfs" "$work/saved-client"
run init -q -b main "$work/plain"
(
  cd "$work/plain"
  run status --porcelain > "$work/empty"
  [[ ! -s "$work/empty" ]]
  echo ordinary > ordinary.txt
  run add ordinary.txt
  run config user.name Fixture
  run config user.email fixture@invalid.example
  run commit -q -m ordinary
  [[ $(run show HEAD:ordinary.txt) == ordinary ]]
)
echo plain > plain.txt
run add plain.txt
[[ $(run show :plain.txt) == plain ]]
if run worktree add --quiet --detach "$work/offline" HEAD >"$work/no-client" 2>&1; then
  echo 'Required LFS checkout succeeded without the client' >&2
  exit 1
fi
if run lfs push --object-id origin "$oid" >"$work/failure" 2>&1; then
  echo 'Missing client unexpectedly succeeded' >&2
  exit 1
fi
[[ ! -e "$work/remote.git/$obj" ]]
cmp "$work/original" "$file"
mv "$work/saved-client" "$core/git-lfs"
mv "$runtime/bin/git" "$work/saved-git"
if run --version >"$work/missing-git" 2>&1; then
  echo 'Missing Git unexpectedly succeeded' >&2
  exit 1
fi
cmp "$work/original" "$file"
mv "$work/saved-git" "$runtime/bin/git"
runtime="$contents/Resources/git"
core="$runtime/libexec/git-core"
codesign --verify --deep --strict "$work/moved app/Sdable.app"
run lfs push --object-id origin "$oid"
cmp "$work/original" "$work/remote.git/$obj"
refs=$(run --git-dir="$work/remote.git" for-each-ref)
[[ -z "$refs" ]]
echo 'PASS missing client, ordinary file, missing-client checkout refusal, restored transfer without refs'

# Keep the real working file intact while simulating missing and corrupt local objects.
mv ".git/$obj" "$work/saved-object"
if run lfs fsck --objects HEAD > "$work/missing" 2>&1; then
  echo 'Missing object was accepted' >&2
  exit 1
fi
printf damaged > ".git/$obj"
if run lfs fsck --objects HEAD > "$work/corrupt" 2>&1; then
  echo 'Corrupt object was accepted' >&2
  exit 1
fi
# Git LFS may record remote properties on fetch. Match the app's isolated transfer store.
run init -q -b main "$work/download"
(
  cd "$work/download"
  run config user.name Fixture
  run config user.email fixture@invalid.example
  run remote add origin "file://$work/remote.git"
  run lfs smudge -- content < "$work/pointer" > "$work/downloaded"
  cmp "$work/original" "$work/downloaded"
  cmp "$work/original" ".git/$obj"
)
cp "$work/download/.git/$obj" ".git/$obj"
cmp "$work/saved-object" ".git/$obj"
run lfs smudge -- "$file" < "$work/pointer" > "$work/restored"
cmp "$work/original" "$work/restored"
cmp "$work/original" "$file"
cmp "$work/before" "$work/home/.gitconfig"
cmp "$work/config" .git/config
[[ $(run rev-parse HEAD) == "$head" ]]
echo 'PASS missing and corrupt object refusal, fetch, recovery, original bytes, HEAD and config'
