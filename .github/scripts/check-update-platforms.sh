#!/bin/bash
set -euo pipefail
if [[ -n "$WINDOWS_RUN" ]]; then
  [[ "$WINDOWS_RUN" =~ ^[1-9][0-9]*$ && -z "$RETRY_RUN" && "$DUAL_MODE" == 1 ]]
fi
if git show-ref --quiet --verify refs/remotes/origin/app-updates; then
  git show refs/remotes/origin/app-updates:latest.json > "$RUNNER_TEMP/current-feed.json"
  jq -e '.platforms | type == "object"' "$RUNNER_TEMP/current-feed.json" >/dev/null
  if jq -e '.platforms | has("windows-x86_64")' "$RUNNER_TEMP/current-feed.json" >/dev/null; then
    DUAL_MODE=1
  fi
fi
if [[ "$DUAL_MODE" == 1 ]]; then
  if [[ "$RETAINED" == true ]]; then
    jq -e '.platforms | has("windows-x86_64")' target/release/bundle/updater/latest.json
  elif [[ -z "$WINDOWS_RUN" || -d target/release/bundle/dmg ]]; then
    echo "Expected a signed Windows candidate and clean Mac build directory" >&2
    exit 1
  fi
fi
