# Verification

Base `568a1202e`. Work performed in a separate worktree. The Web Preview changes in progress in the original checkout were kept separate.

- `openspec validate defer-preview-first-release --strict` passed. The Current Scenario coverage matrix generated successfully. Proposed scenarios and remaining live evidence are listed in [coverage.md](coverage.md).
- `pnpm typecheck` passed for 13 projects. The application-configuration and release-framework Vitest selections passed 23 tests. The Catalog source-size check passed.
- The application-configuration and lifecycle-opening browser selections passed 9 existing tests. The new production App settings case passed separately. The browser used controlled Host IPC.
- Host Preview unit execution stopped during dependency compilation with `No space left on device`. The lower-footprint `cargo check --offline --locked -p sdable-desktop --lib --tests --jobs 2` passed after supplying the existing test sidecar. This checks compilation and test discovery without executing the Rust tests.
- The repository production configuration fails before packaging with `structure_invalid` at `publishing` in `config/environments/production.json`. The same failure reproduced in the original checkout.
- `pnpm release:check` fails in both checkouts because the Codex Connector Release Please version is `1.12.0-sdable.1` while the package expects `1.12.0-sdable.6`.

The production DMG, real Agent execution and explicit Human Accept were not verified. No Release PR, tag, Catalog, or public release was created. The production configuration and Connector version blockers remain open.

## Integration on `67cae371f`

- The Change and both affected Current Specs passed strict OpenSpec validation. The Current Scenario coverage matrix and quality source boundary checks ran successfully.
- TypeScript passed across 12 projects. The application configuration and release framework passed 21 targeted Vitest cases. The two browser selections passed 10 cases with controlled Host IPC, including hidden Preview settings and accessible workspace settings in the production profile.
- The Rust Host test binary compiled. All 19 targeted tests ran and passed across application configuration, session tool projection, and Preview Bundle verification. This includes the production refusal when Preview is disabled and preservation of Evidence and Ready tools.
- The release framework check now passes after the Codex cutover. The patch selects only the App for release and keeps both Preview products in the validation set. Production configuration still stops at the missing `publishing` section. Signed DMG and real Agent acceptance remain open under 2.3.
