# macOS release preparation

The desktop app requires macOS 14.0 (Sonoma) or later on Apple Silicon. Keep the Tauri deployment target and the managed Git distribution support policy aligned. Before release, verify that the packaged app declares 14.0 in Info.plist and its arm64 Mach-O deployment target. Both bundled Git and Git LFS must run on 14.0. Check a clean install, project upgrade, LFS checkout and file transfer on a Mac running Sonoma. A build on a newer host only verifies the declared deployment targets.

Sdable 0.2.3 enables in-app updates for Apple Silicon. Earlier installations need one manual DMG upgrade.

## Signed Git LFS smoke test

On a clean Apple Silicon guest, record `sw_vers` and check that Xcode and its command line tools are absent. Install the notarized DMG, move the app, assess it with Gatekeeper and launch it. Copy [the standalone check](../../quality/checks/verify-lfs-bundle.sh) to the guest and run it with the installed path.

```sh
/bin/bash verify-lfs-bundle.sh "/Applications/Sdable.app"
```

The check uses a disposable copy, an isolated home directory and a local file remote. It exercises the signed filter worker, 8 MiB checkout, missing client, upload without refs, missing or corrupt content and recovery through an isolated fetch. It leaves the installed app intact. Record the OS build and DMG SHA-256 with the result. Check the desktop recovery prompts, project upgrades and authenticated network transfers separately.

## App release draft

Merging an App Release PR on `main` triggers `.github/workflows/app-release-draft.yml`.
It checks out the merge commit, builds the production DMG, notarizes and verifies it,
uploads the verified bytes to the `v<version>` GitHub Release draft, and reads the
remote attachment back before reporting it. Ordinary merges start no macOS build.
The maintainer downloads the attachment, completes the install and real Agent
acceptance, and publishes the draft manually. A GitHub re-run restores the build
material saved by the same run, and a manual retry can reference the original run
id to reuse its saved material instead of rebuilding. Missing attachments are
retried with the same verified bytes and the draft body is refreshed after the
attachment is verified. Local tests cover merge selection, draft creation, retry
and digest verification; real Apple signing, notarization and GitHub draft
downloads require the release environment.

Both macOS workflows import the Developer ID Application certificate into a
temporary keychain for the entire packaging step. The [signing script](../../.github/scripts/package-macos.sh)
passes the identity to Tauri, keeps it available while signing bundled Git
and the app, then signs and verifies the rebuilt DMG before notarization.
It restores the original keychain search list on exit.

To retry a previous release after a workflow fix, dispatch App release draft
from `main` with the original Release PR merge SHA as `commit`. The workflow
loads its signing script from its own revision and builds the selected source
commit. Leave `material-run-id` empty if the failed build produced no artifact.

## App updates

Settings → About provides a download action and circular progress. After the
signed update is downloaded and verified, the App waits for the user to click
**Update and restart**, even when idle. The Host checks for active work at that
point and asks the user to confirm before stopping it. Failed download,
verification or stopping keeps the application open. Retry does not restart
stopped work.

The production profile pins the public key and the HTTPS address of the
app-updates branch. Store its signing key in the SDABLE_APP_UPDATER_V1
Actions secret. Never change the key without a migration plan for existing
installations. The Apple identity and component keys are separate.

After notarization run bash .github/scripts/package-update.sh with the updater
signing key supplied to the signer. It reads the verified DMG, checks the bundle
and Git runtime, and archives the mounted application with symlinks intact.
The release job requires all four artifacts, retains their digests and downloads
the draft attachments to verify them. Never publish a DMG-only draft.

Publishing a stable App release runs app-update-feed.yml. It downloads the
public update files, verifies their digests, signature, signed version and URL,
then advances the app-updates branch without a force push. Retry a failed
promotion with the published tag using workflow_dispatch. To pause distribution,
restore the previous verified latest.json in a new feed commit and suspend
promotion of the affected tag. Users who already downloaded the affected package
must be warned separately. Never roll back project databases automatically.

## Preview Bundles

The first public App release disables Preview. Keep the Web and Tauri Bundle
releases and the public Preview catalog on hold. The test profile continues to
use its local Preview delivery sources.

Preview runtime archives and the catalog retain their existing separate
signature and installer protocol. The selected application configuration supplies
the catalog and archive locations. App updater
metadata cannot substitute for the Preview catalog, or vice versa.
The Host reads available Web/Tauri versions from validated catalog entries on
an explicit Settings check, and reads installed versions from local manifests.
Changing the catalog does not require recompiling the App; an unavailable or
invalid catalog cannot authorize an upgrade or invalidate installed material.

## Acceptance gates

- Review the initial source tree, dependency license texts, notices and brand assets.
- Build and verify the actual `.app` and `.dmg` on the release host.
- Verify Apple Developer ID signing, hardened runtime and notarization.
- On a clean account, install the production App and connect a real Agent. Start
  and resume a Change without Preview, submit other reviewable evidence, perform
  explicit Human acceptance and reopen the installed copy. Repeat startup with
  a configured Preview service to verify that it does not require a Bundle.
- Verify that an idle App waits after download and installs only after the user
  clicks **Update and restart**. Test busy confirmation and cancellation, a new
  Session during download, signature or network failure, stop or persistence
  failure, and installation failure.
- Test the real HTTPS metadata and archives after the user creates the release source.

The isolated automated updater test uses a temporary key, a loopback server and a
fixture `.app`; it proves transport, signature rejection and filesystem replacement.
It does not prove real App restart, Apple signing, notarization or public availability.

## Distributed notices

App packaging stages notices in `apps/desktop/.runtime/notices/`. Web and Tauri
Preview each stage their own notices and include them in the signed archive.
Set `SDABLE_RELEASE_NOTICES=1` on the release package command to reject missing
license texts or unresolved runtime notice inputs. Supplemental source hashes
are recorded in `tooling/build/resources/license-sources.json`. Review the
notices in the final artifact, including those already inside bundled runtimes.

See [Distributed licenses and notices](distributed-licenses.md) for the
packaged layout and [Third-party notices](../../THIRD_PARTY_NOTICES.md) for
the sources and brand-use boundaries.

Generate App metadata from the actual signed archives (include only tested architectures):

```sh
node apps/desktop/scripts/prepare-app-update-manifest.ts 0.1.0 /tmp/latest.json darwin-aarch64=/path/Sdable.app.tar.gz --env production
```

Review release notes and all URLs before publishing. The script requires archive and
signature files and distinct asset filenames across architectures, and never uploads them.

Each Preview writes its archive and candidate `catalog-v1.json` to its own
`.runtime/dist/` directory. If Preview publishing is enabled for a later
release, prepare the catalog from the selected product's output. For example,
to update Web while retaining the Tauri entry from the previous catalog, run
the following from the repository root with a fresh output path.

```sh
node tooling/build/src/prepare-preview-release-catalog.ts web previews/web/.runtime/dist/catalog-v1.json previews/web/.runtime/dist /tmp/catalog.json /path/to/previous/catalog.json --env production
```

The tool verifies signatures, sizes and digests and writes versioned URLs under
the configured Preview publishing base. Verify the remote asset URLs before
replacing the published catalog. The first App release keeps publishing disabled.

### Local Preview test build

The test profile points Preview delivery to `.runtime/local-delivery/preview/catalog.json`. Prepare that material explicitly, then build the App with `--env test`; ordinary startup does not prepare packages or start source services. Settings labels actual `file://` sources as local tests. Production URLs come from the production profile and must be verified before release.
