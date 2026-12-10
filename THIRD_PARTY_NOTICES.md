# Third-party notices

The root [Apache-2.0 license](LICENSE) applies to Sdable's original source
code. It does not replace the licenses or notices of third-party code,
dependencies, or assets.

## License map

| What | Where | Terms |
| --- | --- | --- |
| Sdable's original source | this repository | [Apache-2.0](LICENSE) |
| Sdable's name, wordmark and application icon | [TRADEMARK.md](TRADEMARK.md), `assets/brand/` | [Name and logo policy](TRADEMARK.md): permissive use of the name for factual and compatibility statements, but the identity is not transferred |
| Agent brand marks | `apps/desktop/src/components/agent/AgentMark.tsx`, `apps/desktop/resources/third-party/asset-collections/`, `apps/desktop/resources/third-party/openai-brand/` | Collections under MIT and Apache-2.0 for five marks; OpenAI brand guidelines and Marks usage terms for the Codex mark. Not relicensed under Apache-2.0 |
| Paper Shaders GrainGradient | `@paper-design/shaders-react` and `@paper-design/shaders`, pinned to 0.0.81 | Apache-2.0 |
| Mermaid diagrams | `mermaid`, pinned to 11.17.2 | MIT; the dependency notice collector retains the installed package license and transitive dependency notices |
| Fluent Emoji Flat globe | `apps/desktop/resources/third-party/fluent-emoji/` | MIT, copyright Microsoft Corporation; retained license text and pinned source |
| Dependencies, bundled runtimes and their notices | `apps/`, `previews/`, `connectors/`, `Cargo.toml`, and product-local notices | Each upstream license; see Distribution inventory below |

Nothing in this file grants a trademark right, a brand-use permission, or a
sublicense of a third-party asset.

## Web Preview icon

The Web Preview component list and detail view use Microsoft's Fluent System
Icons `GlobeRegular`, through the shared `GlobeIcon` entry in
`apps/desktop/src/components/ui/icons.tsx` and the pinned `@fluentui/react-icons` dependency.
This is a generic internet glyph, not a browser vendor's brand mark.

Upstream: https://github.com/microsoft/fluentui-system-icons
License: [MIT](https://github.com/microsoft/fluentui-system-icons/blob/main/LICENSE).
Copyright (c) 2020 Microsoft Corporation.
The existing dependency notice collector retains the MIT license text for
`@fluentui/react-icons` in the desktop distribution notices.

## Principle scope globe

The Principle cards use Microsoft's Fluent Emoji Flat
`globe_showing_asia-australia_flat.svg` as the scope control. The unmodified SVG,
its pinned download URL, SHA-256, and the upstream MIT license text are retained
in [apps/desktop/resources/third-party/fluent-emoji/](apps/desktop/resources/third-party/fluent-emoji/).

Upstream: https://github.com/microsoft/fluentui-emoji
License: [MIT](https://github.com/microsoft/fluentui-emoji/blob/main/LICENSE).
Copyright (c) Microsoft Corporation.

## Tauri Preview mark

The Preview component list and detail view use the unmodified official Tauri
color glyph from the [official logo pack](https://tauri.app/assets/logopack.zip).
The retained asset, download identity, SHA-256 and use status are recorded in
[apps/desktop/resources/third-party/tauri-brand/provenance.json](apps/desktop/resources/third-party/tauri-brand/provenance.json).

TAURI is a trademark of The Tauri Programme within the Commons Conservancy.
https://tauri.app/

Sdable and its Preview integration are not official Tauri products and are not
endorsed, certified or approved by the trademark owner. The mark identifies the
integration and is not Sdable's application icon. Tauri's software licenses do not
grant trademark rights; the artwork is not relicensed under Sdable's Apache-2.0
license. See the [official trademark guidelines](https://tauri.app/about/trademark/)
and the retained [brand notice](apps/desktop/resources/third-party/tauri-brand/NOTICE.md).
Permission for this specific logo use has not been confirmed with the rights
holder; adding this notice does not constitute an explicit license grant.

The desktop build explicitly includes this directory at
`third-party-notices/third-party/tauri-brand/NOTICE.md`. Preview artifacts retain
only the notices for their own delivered materials; they do not ship desktop UI marks.

## Paper Shaders GrainGradient

- Used by the Projects brand background and its README banner export.
- Upstream: [Paper Shaders](https://github.com/paper-design/shaders).
- Packages: `@paper-design/shaders-react` and `@paper-design/shaders`, version 0.0.81, integrity-pinned in `pnpm-lock.yaml`.
- License: Apache-2.0. Preserve the original LICENSE and NOTICE files shipped in both npm packages; the dependency notice collector includes them in release artifacts.
- Copyright and attribution are retained from the package NOTICE files, including “Powered by Paper Shaders: https://shaders.paper.design”.
- Sdable configures the upstream component without modifying its source. No visible interface attribution is required.

## Agent brand marks

`apps/desktop/src/components/agent/AgentMark.tsx` is the single artwork source for Agent
identification: one borderless vector mark per integrated adapter, rendered in the
current theme foreground color. No raster tile, background plate or second
per-Agent artwork exists in the tree.

These marks are third-party brand assets. They are not relicensed under Sdable's
Apache-2.0 license, and their respective rights holders retain the applicable
copyright and trademark rights. Five marks are collection artwork: geometry was
retained from the collections below, fills were normalized to `currentColor`, and
the Claude Code and Pi view boxes were tightened to the artwork bounds. App tiles,
background plates and shadows are not included. The Codex entry instead renders the
official OpenAI Blossom with the black and white variants OpenAI ships, one of which
is selected by theme.

| Mark | Adapter id | Recorded geometry source | Collection license |
| --- | --- | --- | --- |
| Codex | `codex` | Official OpenAI Blossom, `OAI_OpenAI-Blossom_Black.svg` and `OAI_OpenAI-Blossom_White.svg` from the 2026-09-21 download, digest-pinned in [`apps/desktop/resources/third-party/openai-brand/provenance.json`](apps/desktop/resources/third-party/openai-brand/provenance.json) | OpenAI brand guidelines and Marks usage terms: limited, non-exclusive, non-transferable permission, not an Apache-2.0 grant |
| Cursor | `cursor` | [LobeHub `cursor.svg` 1.95.0](https://cdn.jsdelivr.net/npm/@lobehub/icons-static-svg@1.95.0/icons/cursor.svg) | MIT, copyright 2023 LobeHub |
| OpenCode | `opencode` | [LobeHub `opencode.svg` 1.95.0](https://cdn.jsdelivr.net/npm/@lobehub/icons-static-svg@1.95.0/icons/opencode.svg) | MIT, copyright 2023 LobeHub |
| Claude Code | `claude` | [LobeHub `claudecode-color.svg` 1.95.0](https://cdn.jsdelivr.net/npm/@lobehub/icons-static-svg@1.95.0/icons/claudecode-color.svg) | MIT, copyright 2023 LobeHub |
| DeepSeek | `deepseek` | [Dashboard Icons `deepseek.svg` at `6a5783cb262bcaca91c2520db9538cddfd6ab921`](https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@6a5783cb262bcaca91c2520db9538cddfd6ab921/svg/deepseek.svg) | Apache-2.0 collection license |
| Pi | `pi` | [Dashboard Icons `pi-coding-agent.svg` at `6a5783cb262bcaca91c2520db9538cddfd6ab921`](https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons@6a5783cb262bcaca91c2520db9538cddfd6ab921/svg/pi-coding-agent.svg) | Apache-2.0 collection license |

Both collection licenses are vendored and digest-pinned in
[`apps/desktop/resources/third-party/asset-collections/sources.json`](apps/desktop/resources/third-party/asset-collections/sources.json):
[lobe-icons.LICENSE](apps/desktop/resources/third-party/asset-collections/lobe-icons.LICENSE) and
[dashboard-icons.LICENSE](apps/desktop/resources/third-party/asset-collections/dashboard-icons.LICENSE).
`apps/desktop/scripts/build-app-runtime.ts` declares these assets to the shared
notice collector, so the pinned texts travel with the desktop artifact.

On 2026-09-21 every mark was re-verified against its recorded source: the path data
in `apps/desktop/src/components/agent/AgentMark.tsx` for `cursor`, `opencode` and `claude`
matches `@lobehub/icons-static-svg@1.95.0` verbatim, `deepseek` and `pi` match
Dashboard Icons commit `6a5783cb262bcaca91c2520db9538cddfd6ab921`, and `codex`
matches the retained official Blossom file byte for byte. Both vendored collection
license texts were fetched from their recorded commit URLs and their SHA-256 digests
matched the values in `apps/desktop/resources/third-party/asset-collections/sources.json`. Claude Code and
Pi were tightened locally from upstream view boxes `0 0 24 24` and `0 0 800 800`;
the five collection marks use `currentColor`, while the Codex mark keeps OpenAI's
black and white variants.

The raster tiles that previously lived in `src/assets/agent-icons/` were removed on
2026-09-21 together with their duplicate copies of these two license texts. Recorded
origins were: Codex extracted from the installed Codex App
(`icon-codex-dark-color.png`, under [OpenAI brand terms](https://openai.com/brand/)),
Cursor from its [official brand assets](https://cursor.com/brand) dark 2.5D icon,
`claudecode-color.svg` rasterized with `sips -Z 96`, and Dashboard Icons
`deepseek.svg`, `opencode.svg` and `pi-coding-agent.svg` resized the same way.
Mixed raster provenance, a moving CDN URL that was never a pinned revision, and an
unsettled [DeepSeek distribution-use](https://cdn.deepseek.com/policies/en-US/deepseek-open-platform-terms-of-service.html)
question did not meet the open-source artwork boundary. This record keeps that
provenance auditable; the removed files remain in Git history.

These observations establish provenance, not a blanket permission grant. Product
names and logos remain trademarks of their owners; the marks identify the selected
integration and imply no endorsement or partnership. Review current brand-use
conditions, including [Cursor](https://cursor.com/brand), [OpenCode](https://opencode.ai/brand)
and DeepSeek terms, before public distribution.

Sdable's own name, wordmark and application icon are not third-party marks; their
usage scope is stated in [TRADEMARK.md](TRADEMARK.md).

Reusing these marks is each owner's decision, not Sdable's: this project does not
sublicense them. Naming follows the same discipline as the marks — the interface
says "Cursor", never "Cursor AI" or "Cursor Code", and no Agent name is used in
Sdable's product, company, domain or channel names. The vendor terms behind each
mark, including the permission wording for Anthropic, DeepSeek and OpenAI, are
recorded in
[docs/release/agent-brand-use-review.md](docs/release/agent-brand-use-review.md).

## OpenAI brand assets

The maintainer obtained OpenAI's official logo package from
[openai.com/brand](https://openai.com/brand/) on 2026-09-21, after accepting the
OpenAI Marks usage terms. Retained under
[`apps/desktop/resources/third-party/openai-brand/`](apps/desktop/resources/third-party/openai-brand/provenance.json) are the
OpenAI Blossom and the OpenAI wordmark, each in black and white, with digests
recorded in `provenance.json`. That package contains the OpenAI company marks only;
it does not include a Codex product mark.

These files stay under OpenAI's brand guidelines and Marks usage terms: a limited,
non-exclusive, non-transferable permission that requires following the guidelines,
keeping the marks less prominent than Sdable's own, following guide updates, and
stopping promptly if OpenAI terminates the permission. They are not relicensed
under Apache-2.0.

## Dependencies and distributed runtimes

Package dependencies and bundled executables retain their upstream licenses.
For example, the staged `@fission-ai/openspec` package remains MIT-licensed;
the Apache-2.0 metadata on `sdable-openspec-runtime` covers Sdable's wrapper,
not OpenSpec or its dependencies.

This file records directly included source and known asset provenance. It is
not a complete inventory of the npm, Cargo, Swift, Tilt, Git, or browser runtime
dependencies. App and Preview Bundle release preparation must verify and
include their required license texts and notices in the distributed artifacts.

## Distribution inventory

`tooling/build/src/stage-third-party-notices.ts` collects each product's declared
npm, Cargo, Swift and supplemental material inputs. App preparation includes its
OpenSpec closure and UI asset notices in `apps/desktop/.runtime/notices`;
Web and Tauri Preview preparation write separate notices under their own staging
roots. The independent Codex package retains its source, patch and dependency
notices. Tilt's fixed upstream asset keeps its matching notice inventory under
`third-party/tilt/` and includes it in that asset's distribution.
The App and Preview notice directories retain `TRADEMARK.md` and this document
with the original LICENSE/NOTICE texts for their own material closures. The staged layout and how to read it are described in
[distributed licenses](docs/release/distributed-licenses.md).
Supplemental texts and their exact source URL/hash are recorded in
[license-sources.json](tooling/build/resources/license-sources.json). This is a conservative
inventory; it includes some build-only dependencies and does not relicense any code.

`use-composed-ref` 1.4.0 declares MIT in its package.json at the exact release
commit. That declaration is retained alongside the complete SPDX v3.27.0 MIT
standard text. Upstream did not supply a software-specific LICENSE or copyright
statement; the standard placeholders are preserved, with no invented copyright
holder. Set `SDABLE_RELEASE_NOTICES=1` when packaging to check the inventory.
Missing texts or runtime notice inputs fail that check. Browser/Swift/Go transitive runtime
notices still require artifact-specific review; the root LICENSE is not that proof.

When locked Swift checkouts are present, the collector verifies each checkout's
revision against `previews/web/native/Package.resolved` and retains root and nested
LICENSE/NOTICE files, including vendored source notices. The inspected Web Preview
1.1.11 archive also retains Playwright's LICENSE/NOTICE/ThirdPartyNotices and both
Chromium headless-shell LICENSE files. This confirms those texts are present, not
that every obligation of every runtime has been reviewed.

The arm64 Tilt 0.37.7 binary is bound by SHA-256 to
[its notice inventory](third-party/tilt/manifest.json). Its embedded build information
lists 234 modules: 233 third-party modules have original notices in the matching
source revision's vendor tree, and Tilt itself uses its root license. All module
versions/replacements match vendor/modules.txt. The Go 1.26.3 standard-library
license is also retained. Packaging rejects a different binary or changed notice
text until its inventory is refreshed. These are source and text-presence checks,
not a legal conclusion or a qualification of another platform's binary.
