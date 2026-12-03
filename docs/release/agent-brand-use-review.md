# Agent brand use review

Status: review input for release preparation. This record is evidence for a human
decision. It is not a legal opinion, not a clearance, and not a claim that any
vendor has approved Sdable's use of its marks.

## What Sdable actually ships

Six borderless vector marks live in `src/components/agent/AgentMark.tsx`, one per
integrated adapter, and are used only to show which Agent the Human selected. No
other third-party brand artwork remains in the tree; the raster tiles were removed
and the geometry, collection licenses and pinned revisions are recorded in
[THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md). Sdable's own name and logo
are covered by [TRADEMARK.md](../../TRADEMARK.md).

Because every mark is one row in one registry, a per-vendor decision is a small,
reviewable change: a mark can be replaced by a neutral, non-branded glyph without
touching any other surface.

## Vendor terms retrieved on 2026-09-21

| Adapter | Vendor | Governing document | What it says | Practical reading for Sdable |
| --- | --- | --- | --- | --- |
| `claude` | Anthropic, PBC | [Trademark Guidelines](https://www.anthropic.com/legal/trademark-guidelines), effective 2024-08-01 | "You may only use our trademarks as specifically permitted by us and only in materials we approve beforehand." No alterations of color, font or proportion; no implied sponsorship, endorsement or affiliation; press and web use goes through marketing@anthropic.com. | Requires prior approval on its face. A nominative-use argument may exist under trademark law, but the text asks for advance permission. |
| `codex` | OpenAI | [Brand guidelines](https://openai.com/brand/) and its [Marks usage terms](https://openai.com/policies/) | Marks cover anything used to identify OpenAI goods or services, including names, logos, icons and design elements; using them means agreeing that OpenAI owns them and benefits from the goodwill. Permission is granted but limited: follow the brand guidelines, it is non-exclusive and non-transferable, the Marks may not be featured more prominently than your own, guide updates must be followed within a reasonable time, OpenAI may review the use and require changes, and permission may be terminated with prompt effect. Model names are not permitted in app titles, and the GPT brand may not be used in app, product, developer or company names. | A conditional permission rather than a gate, and the artwork condition is now met: the `codex` entry renders the official OpenAI Blossom from the 2026-09-21 download, with OpenAI's own black and white variants, only to identify the connected Agent and always less prominent than Sdable's own branding. Residual point: the permission is non-transferable while the repository is public. |
| `cursor` | Anysphere, Inc. | [Brand guidelines](https://cursor.com/brand) | Offers downloadable logo, app-icon and avatar assets "to represent Cursor consistently and accurately"; naming rule: "Refer to us as Cursor. Not Cursor AI or Cursor Code." | Assets are published for representation use and Sdable labels the adapter "Cursor". No advance-permission language was found on that page. |
| `deepseek` | DeepSeek | [Open Platform Terms of Service](https://cdn.deepseek.com/policies/en-US/deepseek-open-platform-terms-of-service.html) §5.2–5.3 | "Without our permission, you or your end users shall not use any trademarks, service marks, trade names, domain names, website names, company logos (LOGOs), URLs, or other prominent brand features related to the Services, including but not limited to 'DeepSeek'"; no implied relationship beyond technology provider and API user; no prominent or side-by-side logo placement that misleads. | Explicit permission requirement. Sdable's DeepSeek adapter is configuration-only and ships no DeepSeek runtime, which lowers exposure but does not by itself satisfy the clause. |
| `opencode` | Anomaly | [Brand guidelines](https://opencode.ai/brand), repository [anomalyco/opencode](https://github.com/anomalyco/opencode) (MIT) | "Resources and assets to help you work with the OpenCode brand", with downloadable PNG and SVG files. | Assets are published for working with the brand; no restriction language surfaced on that page. |
| `pi` | Earendil (Mario Zechner) | [pi.dev](https://pi.dev/), repository [earendil-works/pi](https://github.com/earendil-works/pi) (MIT, npm `@earendil-works/pi-coding-agent`) | The site publishes the logo with "Copy SVG" and "Download SVG" plus a press kit; the repository is MIT. No trademark or brand policy was found. | Lowest-friction of the six; the vendor publishes the mark for reuse and the software is MIT. |

Notes on method and limits:

- `openai.com` returns HTTP 403 to automated requests. The OpenAI brand page was
  read from a public web archive snapshot of `https://openai.com/brand/`
  (2026-01-01), and the maintainer read the live "Marks usage terms" in a browser
  on 2026-09-21; the conditions above come from that reading.
- Anthropic, Cursor, OpenCode, DeepSeek and pi.dev were retrieved live on
  2026-09-21. Quotations are kept to the shortest phrase needed to identify the
  rule; the linked documents govern.
- This record captures what the six vendors publish. It does not decide whether
  identification use of a mark inside an open-source client application is
  permitted by law or by each vendor's terms.

### OpenAI conditions against Sdable today

| OpenAI condition | Sdable now |
| --- | --- |
| Use the Marks only while adhering to the brand guidelines | The Codex entry renders the official OpenAI Blossom exactly as downloaded, keeping OpenAI's black and white variant per theme, at 16-18 px. Nothing is stretched, recoloured or combined with another logo. |
| Permission is non-exclusive and non-transferable | Sdable grants nothing: `THIRD_PARTY_NOTICES.md` states the marks are not relicensed under Apache-2.0 and that brand rights stay with their owners. Residual point: the repository is public, so the artwork travels with the source. |
| Do not feature the Marks more prominently than your own | The product identity is Sdable's own wordmark and application icon; the Agent mark is a small glyph inside a selector, sheet header or the Composer. |
| Follow guide updates within a reasonable time | Re-check the brand page before each release and record the outcome in this file. |
| OpenAI may review the use and require changes | This is exactly the standing response plan below. |
| Permission may be terminated and use must stop promptly | Same response plan: replace the one mark with a neutral glyph and record it. |
| No model names in app titles; no GPT brand in app, product, developer or company names | The app is Sdable. Codex and the other Agent names appear only as adapter labels inside the interface, never as a product, company or channel name. |

## Prior art: how a comparable project declares it

[farion1231/cc-switch](https://github.com/farion1231/cc-switch) is an MIT-licensed
desktop switcher for Claude Code, Codex, OpenCode and similar tools. Retrieved
2026-09-21, it ships the Claude and other provider marks and declares nothing about
them:

- `src/icons/extracted/claude.svg` — the path geometry is identical to LobeHub's
  `claude.svg` from the same MIT collection Sdable uses, but the file keeps only
  `<title>Claude</title>` and no collection, license or attribution note.
- `src/icons/extracted/index.ts` — states that this is a "hand-curated icon index
  with optimized SVG content and custom name mappings", and that automatic
  regeneration is intentionally unsupported.
- `src/icons/extracted/metadata.ts` — per-icon metadata carries only name,
  display name, category, keywords and default colour. There is no source or
  license field.
- `src/components/BrandIcons.tsx` — renders the marks as `<img src={ClaudeSvg}
  alt="Claude">` under a `// 导入本地 SVG 图标` comment.
- `src/assets/icons/claude.svg` — a second, differently sourced Claude mark in
  iconfont-export format (`p-id`, export timestamp, 1024 view box).
- `src/icons/extracted/openai.svg` — the OpenAI Blossom at 24 x 24. The project has
  no Codex-specific mark, so an OpenAI-backed entry is shown with the Blossom, which
  matches the artwork Sdable now renders for `codex`.
- No `NOTICE`, `TRADEMARK` or attribution file exists. The README (en, zh, ja, de),
  CONTRIBUTING, SUPPORT, SECURITY, the i18n locale files and the in-app About
  section contain no trademark, non-affiliation or disclaimer statement.

Reading: shipping provider marks without any declaration is common practice in this
ecosystem, and the copyright position behind those marks is often a permissive
collection license. That is evidence of practice, not permission: the repository
shows no vendor approval, and the Anthropic and DeepSeek clauses above are
unchanged by it. It does show that Sdable's current position is already stricter
than a widely used peer, because Sdable records provenance, pins the collection
licenses and publishes this review.

## Open items before publishing

1. Anthropic and DeepSeek: obtain written permission, or replace the `claude` and
   `deepseek` rows with neutral, non-branded glyphs.
2. OpenAI: the Marks usage terms read on 2026-09-21 grant a conditional permission,
   the mapping above is satisfied, and the artwork is now the official download. One
   follow-up remains: re-check the guide before each release and record the outcome
   here, because the permission can be revised or terminated.
3. Cursor, OpenCode and Pi: keep the marks, keep the naming rules (Cursor is
   "Cursor", not "Cursor AI" or "Cursor Code") and keep the artwork unmodified.
4. Whatever is decided, keep `THIRD_PARTY_NOTICES.md` accurate: the marks are not
   relicensed under Apache-2.0 and brand rights stay with their owners.

Recorded outcomes belong in this file or in `THIRD_PARTY_NOTICES.md`; neither may
be read as vendor approval until a vendor actually grants it.

## Decision

Maintainer decision on 2026-09-21: keep all six marks and respond if a vendor
objects, instead of seeking clearance first or replacing the marks now.

Follow-up decision on 2026-09-21: the `codex` entry renders the official OpenAI
Blossom from the package downloaded after accepting the Marks usage terms, instead
of the collection-derived Codex product mark. The maintainer observed that Codex's
own site uses the Blossom for the same service; that is the maintainer's
observation rather than an independently retrieved record, because `openai.com` and
`chatgpt.com` return HTTP 403 to automated requests.

Reasoning behind the decision:

- The artwork's copyright position is already closed: one registry, pinned upstream
  revisions, MIT or Apache-2.0 collection licenses, and license texts that are
  digest-verified and staged into the release notices.
- The use is nominative and minimal. Each mark is a small monochrome glyph, with no
  tile, plate or shadow, shown where the interface identifies which Agent the Human
  selected. It is never Sdable's own identity, never the application icon, never a
  marketing banner, and no surface claims a partnership or endorsement.
- Cursor, OpenCode and Pi publish their marks for representation use. Only Anthropic,
  DeepSeek and OpenAI state a permission requirement on the face of their terms.
- The cost of changing course stays low: one row in `AgentMark.tsx` plus one notices
  row, with the `agent-brand` Test Definition keeping the mapping honest.

Standing response plan if a vendor asks Sdable to stop:

1. Replace that adapter's mark with the neutral fallback in `AgentMark.tsx`, or with a
   generic Agent glyph, and keep the adapter name as plain text.
2. Record the request, its date and the outcome in this file and in
   `THIRD_PARTY_NOTICES.md`; leave the Apache-2.0 code and the other marks unchanged.
3. Do not contest the request in public. The change is cheap and reversible if the
   vendor later grants permission.

What this decision does not do: it is not a claim that any vendor approved the use.
OpenAI's Marks usage terms grant a conditional permission, and Sdable's use is mapped
against those conditions above. Anthropic and DeepSeek still require permission on
the face of their terms. The decision accepts a residual, bounded risk: a vendor may
review the use and require a change, and Sdable will make it.
