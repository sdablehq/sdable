# Engineering checks

Run commands from the repository root. Use Node 24, the pinned pnpm and Rust. On a supported Mac, `pnpm run setup` prepares the desktop environment. For the standalone Rust import parser, run `cargo fetch --locked --manifest-path quality/checks/rust-imports/Cargo.toml` before working offline.

| Command | Scope |
| --- | --- |
| `pnpm check` or `pnpm test:fast` | Architecture, strict types and release structure in the current checkout |
| `pnpm check:architecture` | Actual dependencies, Provider ownership, test isolation and default desktop permissions |
| `pnpm typecheck` | Generated interfaces, application, scripts, tools and checks |
| `pnpm release:check` | Release manifests and public specification rules |
| `pnpm check:rust` | Locked workspace check, Host lint rules and Host build in the test build context |
| `pnpm check:storage` | Core migrations and all desktop reopen checks using a database created from the pinned historical commit. Requires its Git objects and local Cargo dependencies. |
| `pnpm check:frontend` | Production frontend build, artifact isolation and chunk budgets |
| `pnpm check:bundle` | Built frontend and existing macOS bundle. Set `SDABLE_TEST_APP_BUNDLE` to select an explicit candidate. |
| `pnpm test:full` or `pnpm check:release` | Fast, Rust, storage, frontend and bundle checks, stopping at the first failure |

The full command requires an existing app at `target/release/bundle/macos/Sdable.app` under the default target directory, or an explicit bundle. It does not build, publish or sign a release. Use an isolated checkout and a matching package for release decisions. CI also compares the actual SQLite layout with the base revision using `python3 quality/checks/project-layout.py BASE_COMMIT`.

Run `node quality/tools/check-storage-compatibility.ts --executable PATH` to compare a compiled storage manifest with the release lock. For offline Git LFS verification follow the [macOS guide](../docs/release/macos.md). Record actual app behavior separately using [Golden Journeys](../docs/plans/golden-journeys.md).

Native commands return their exit codes and write diagnostics to the terminal or CI logs. Previous run records remain historical evidence. No catalog, source snapshot, report server or API credentials are required for the fast checks.
