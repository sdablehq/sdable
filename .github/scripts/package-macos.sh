#!/bin/bash
# The CI job owns the signing identity until the managed Git runtime, app and
# repacked disk image have all been signed. Tauri removes its own temporary
# keychain before package-tauri.ts finalizes the bundle.
set -euo pipefail
: "${RUNNER_TEMP:?}" "${APPLE_CERTIFICATE:?}" "${APPLE_CERTIFICATE_PASSWORD:?}" "${APPLE_TEAM_ID:?}"

directory=$(mktemp -d "$RUNNER_TEMP/sdable-signing.XXXXXXXX")
keychain="$directory/signing.keychain-db"
certificate="$directory/signing.p12"
previous=()
cleanup() {
  local status=$?
  if [[ -f "$keychain" ]]; then
    security delete-keychain "$keychain" || status=1
    security list-keychains -d user -s "${previous[@]}" || status=1
  fi
  # securityd can leave sidecar files in this private temporary directory.
  rm -rf -- "$directory" || status=1
  exit "$status"
}
trap cleanup EXIT

security list-keychains -d user > "$directory/search-list"
while read -r path; do
  path=${path#\"}
  path=${path%\"}
  if [[ -n "$path" ]]; then previous+=("$path"); fi
done < "$directory/search-list"
if [[ ${#previous[@]} -eq 0 ]]; then
  echo "Could not read the original keychain search list." >&2
  exit 1
fi

password=$(openssl rand -hex 32)
printf '%s' "$APPLE_CERTIFICATE" | base64 --decode > "$certificate"
unset APPLE_CERTIFICATE
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$certificate" -k "$keychain" -f pkcs12 -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
unset APPLE_CERTIFICATE_PASSWORD
rm -f "$certificate"
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" > /dev/null
unset password
security list-keychains -d user -s "$keychain" "${previous[@]}"

# Only pass an existing signing identity to Tauri. Do not give it the P12 again.
identity=$(security find-identity -v -p codesigning "$keychain" | awk -F '"' '$2 ~ /^Developer ID Application: / { print $2 }')
if [[ "$identity" != "Developer ID Application: "*" ($APPLE_TEAM_ID)" || "$identity" == *$'\n'* ]]; then
  echo "Expected one valid Developer ID Application identity for the configured team." >&2
  exit 1
fi
export APPLE_SIGNING_IDENTITY="$identity"
pnpm package:dmg --env production

# The final image is regenerated after Tauri signs the initial DMG.
images=(target/release/bundle/dmg/*.dmg)
if [[ ${#images[@]} -ne 1 || ! -f "${images[0]}" ]]; then
  echo "Expected exactly one packaged DMG." >&2
  exit 1
fi
codesign --force --keychain "$keychain" --sign "$identity" --timestamp "${images[0]}"
codesign --verify --strict "${images[0]}"
