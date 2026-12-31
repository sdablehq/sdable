# Public materials verification

- README English/Chinese local links resolve; build instructions retained separately.
- Both READMEs use `docs/assets/sdable.svg`. Run `node assets/brand/terrain/export-readme-banner.ts --check` to verify
  the banner and the three desktop backgrounds. The optional PNG comes from the same SVG.
- Agent brand marks converged to one borderless vector registry; the removed raster
  tiles keep their provenance record in `THIRD_PARTY_NOTICES.md` and their collection
  license texts are digest-pinned under `third-party/asset-collections/`.
- Notice staging: 973 npm/Cargo/Swift/Go packages when locked Swift checkouts supplied;
  every Swift checkout revision verified against Package.resolved. Supplemental
  license sources are SHA-256 verified. The inventory includes exact-version declarations and explicitly identified canonical texts.
- A temporary archive using the Tauri Preview layout contains index.json, Tilt LICENSE,
  supplemental source records and nested Swift notices. This is a packaging check,
  not a freshly signed Preview release or a full App/DMG acceptance result.
- Existing Web Preview 1.1.11 archive contains Playwright and Chromium license texts.
- Public repository, installer download, workflow recording, Apple signing/notarization,
  final artifact/legal review and brand-use clearance remain release work.

Removed current-tree internal reports were unreferenced by Current Spec and retained
build documentation. Active verification provenance with private paths remains flagged
for a reviewed public replacement. No existing Git history was rewritten.

Release-script review follow-up:

- `node --test scripts/release-packaging.test.mjs` passes two regression tests.
  A clean temporary tree exercises the production Preview package entry, digest,
  archive cache, tar output and catalog signing. Fixture download/build producers
  establish Tilt, OpenSpec and Web Swift inputs before a checking collector runs.
  Both archives include notices; the second run hits both archive caches; strict
  notice failure still blocks packaging. This is orchestration proof, not a clean
  network download, Swift compilation or final signed release qualification.
- Same-basename arm/Intel App inputs fail before latest.json is written; distinct
  filenames generate distinct URLs. This does not assert Intel release readiness.

Fixed-version license follow-up:

- OGL 1.0.11 npm metadata declares Unlicense, not MIT. Its complete Unlicense
  README section at release gitHead b9e653ccac8e08211ce0678695d0a01f722e1fc2
  is now retained and hash checked by the existing supplemental collector.
- Tilt 0.37.7 arm64 binary build info identifies source commit
  2b3a4064c6ba84e86c93258c085b498e5364a44b and 234 Go modules. All 233 external
  module versions/replacements match that source's vendor/modules.txt and have
  original notices. Tilt's own root license and the Go 1.26.3 license are retained.
  Manifest binds the inspected source archive, build info, vendor module list,
  binary and 149 deduplicated original text files by SHA-256.
- `node --test scripts/tilt-notices.test.mjs` proves a changed binary or changed
  notice is rejected. After the canonical MIT supplement, actual strict staging reports 972 packages,
  no missing texts and no runtime inventory gaps. No author/copyright statement
  was invented.
- This closes the recorded Tilt text-presence inventory gap for this exact arm64
  binary. It does not assert all legal obligations or brand permissions are cleared.

Canonical MIT supplement and inventory gate follow-up:

- `use-composed-ref` 1.4.0 declaration is retained byte-for-byte from its exact
  release commit ea2c9d969f2f90a349f4c99338b806423824cea2; it equals package.json
  in the npm tarball. Full text is the SPDX v3.27.0 MIT standard, with its original
  placeholders. This is not an upstream software-specific LICENSE or copyright
  attribution. Both source hashes are independently checked by the collector.
- `node --test scripts/tilt-notices.test.mjs` passes both tests without skips.
  The complete reviewed Tilt manifest is pinned by byte digest: deleting one/all
  packages, changing a version, dropping a replacement or dropping an extra
  NOTICE fails before reading the binary. Binary/text mutation rejection remains.
  Both actual module replacements survive into the output inventory.
- A passing strict inventory means the configured material checks passed. Final
  packaged-artifact inspection, license applicability and brand review remain
  separate; this result is not legal approval or permission to publish.
