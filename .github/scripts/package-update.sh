#!/bin/bash
# Archive the exact notarized app users get from the DMG, including Git symlinks.
set -euo pipefail
version=$(cat apps/desktop/version.txt)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
bundle=target/release/bundle
image="$bundle/dmg/Sdable_${version}_aarch64.dmg"
directory="$bundle/updater"
mkdir -p "$directory"
archive="$directory/Sdable_${version}_aarch64.app.tar.gz"
mount=$(mktemp -d)
trap 'hdiutil detach "$mount" >/dev/null || true; rmdir "$mount" || true' EXIT
xcrun stapler validate "$image"
hdiutil attach "$image" -nobrowse -readonly -mountpoint "$mount"
app="$mount/Sdable.app"
[[ "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" == "$version" ]]
[[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" == com.sdable.desktop ]]
[[ -x "$app/Contents/Resources/git/bin/git" && -L "$app/Contents/Resources/git/libexec/git-core/git-add" ]]
codesign --verify --strict --deep "$app"
spctl --assess --type execute --verbose=4 "$app"
COPYFILE_DISABLE=1 /usr/bin/tar -czf "$archive" -C "$mount" Sdable.app
apps/desktop/node_modules/.bin/tauri signer sign --app-version "$version" -p "" "$archive" >/dev/null
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PATH
node apps/desktop/scripts/prepare-app-update-manifest.ts --env production "$version" "$directory/latest.json" "darwin-aarch64=$archive"
