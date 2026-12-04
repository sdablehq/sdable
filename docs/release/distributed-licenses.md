# Distributed licenses and notices

This document describes what a recipient of a packaged artifact receives and how to
read it. It is not a legal opinion, and it is not proof that every obligation has
been reviewed.

## What ships

Each product stages its own dependency notices using
`tooling/build/src/stage-third-party-notices.ts`.

- **macOS App and DMG** — `apps/desktop/host/tauri.conf.json` maps
  `../.runtime/notices/` to the bundle resource `third-party-notices/`.
- **Preview Bundle archives** — `previews/web/scripts/package.ts` and
  `previews/tauri/scripts/package.ts` each copy that product's notices into
  `third-party-notices/` before signing the archive.

## What is inside that directory

| Path | Content |
| --- | --- |
| `LICENSE` | Sdable's Apache-2.0 license |
| `TRADEMARK.md` | Sdable's name and logo policy |
| `THIRD_PARTY_NOTICES.md` | Human-readable notices: license map, Paper Shaders, Agent brand marks, OpenAI brand assets, inventory notes |
| `npm/@paper-design__shaders-react@0.0.81/` and `npm/@paper-design__shaders@0.0.81/` | Paper Shaders Apache-2.0 LICENSE and NOTICE texts |
| `npm/`, `cargo/`, `swift/` | One directory per dependency, holding that package's original LICENSE/NOTICE texts |
| `git/` | Upstream GPL-2.0 text for the bundled Git runtime and the license of the relocatable packaging build |
| `third-party/` | Supplemental assets and vendor provenance declared by that product, such as App brand notices or Tauri Preview CUA notices |
| `index.json` | Generated inventory: package, version, declared license, retained text paths, supplemental source URLs and any missing texts; delivered runtimes that are not npm, Cargo or Swift packages appear as `binary` records such as `git` |

## How to read it

1. Start with `THIRD_PARTY_NOTICES.md`. Its license map says which terms apply to
   which part of the product.
2. For one dependency, open its directory under `npm/`, `cargo/` or `swift/`. The
   text there is the original upstream text, not a paraphrase.
3. Read `index.json` for the machine-readable inventory. Its `missing` array lists
   packages whose license text was not found in the installed package root;
   release packaging with `SDABLE_RELEASE_NOTICES=1` fails on entries in
   `missing` or `runtimeGaps`.
4. For the Agent brand marks, `THIRD_PARTY_NOTICES.md` names each source and its
   pinned revision, and `docs/release/agent-brand-use-review.md` records the vendor
   terms and the standing response plan if a vendor requires a change.

## Limits

- The inventory is conservative: it can include build-only dependencies, and it
  does not relicense anything.
- Browser, Swift and Go runtime notices inside Preview bundles still need
  artifact-specific review. The root license is not that proof.
- Nothing here clears trademark use. It records which terms apply and where the
  evidence lives.
