# Code structure

Sdable remains one polyglot workspace, with three explicit ownership boundaries:

- `src/` is the React projection. It owns presentation state and calls the typed desktop bridge in `src/lib/desktop.ts`; it does not own lifecycle authority.
- `src-tauri/` is the native desktop Host. It owns Tauri commands, provider processes, Preview processes, IPC validation, and projection invalidation.
- `crates/sdable-core/` is the Rust authority layer. It owns durable project, Change, Attempt, Session, Evidence, Candidate, and Accept rules without depending on Tauri or React.

Keeping these layers in one repository is intentional. Moving the React tree or Core into another repository/package would add build and release boundaries without changing authority or execution behavior. New code should instead enter the nearest existing owner:

1. Deterministic lifecycle or persistence rules go to `sdable-core`.
2. OS, process, resource, or IPC behavior goes to `src-tauri`.
3. Human interaction and projection state go to `src`.

Large modules are split by responsibility while retaining their established authority boundary. Rust `include!` files under `src-tauri/src/commands`, `src-tauri/src/agents`, and focused Core folders are physical parts of their parent module; this preserves private invariants while preventing one unreviewable source file. `ProjectEntry` delegates state projection and action families to focused hooks and keeps JSX composition in the entry component.

`pnpm check -- source-size` rejects behavioral source files over 1000 physical lines. It scans JavaScript, TypeScript, TSX, Rust, Sass, and CSS while excluding dependencies, staged runtime bundles, build output, generated schemas, Git data, and managed worktrees. Cohesive declarative catalogs may receive a finite higher limit only through an exact-path entry in `scripts/source-size-policy.mjs`; every entry must name its catalog kind, semantic validator, and reason, and stale or invalid entries fail closed. The check runs first in `pnpm check:release` so an oversized file cannot enter the release path.
