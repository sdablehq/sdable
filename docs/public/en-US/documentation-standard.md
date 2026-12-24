---
type: Documentation Standard
title: Public documentation standard
description: Use Open Knowledge Format v0.2 for bilingual technical guides.
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: okf
    resource: "https://github.com/GoogleCloudPlatform/open-knowledge-format/blob/main/SPEC.md"
    title: Okf
---

[简体中文](../documentation-standard.md) · [Documentation](index.md)

# Scope and structure

Keep public guides in `docs/public/` using Markdown and YAML front matter. Use `index.md` to group pages and reserve `log.md` for history. Only the root index declares `okf_version`. Other indexes have no front matter. Each concept has a nonempty `type`.[^okf]

Keep existing Chinese URLs and add the same paths under `en-US/`. Link each pair both ways. Update both pages together, including warnings, examples, identifiers, platform limits and links. Preserve original licenses and attribution. The App and Connector Catalog have separate versions and generated English changelogs with optional Simplified Chinese translations. LLM mode requires both languages.

# Sdable metadata

Include a clear title, a one-sentence description, tags, status and the actual author or tool and timestamp with time zone under `generated`. A stable page can be read as guidance. Its status does not certify implementation or human acceptance. Record sources with matching footnote IDs, date-sensitive baselines and any expiry in `stale_after`. Reserve `verified` for actual verification events.

# Review

Describe inputs, results, responsibility, implementation, provider mappings and support limits. Distinguish shared tools from native entry points and unverified paths from unavailable ones. See [integration policy](agent-capabilities/integration.md). OpenSpec governs product behavior.

Check metadata, index coverage, relative links, language links, footnotes and sensitive content. Exclude credentials, personal paths, conversations and internal working notes. Credit upstream material and disclose changes without implying endorsement.

[^okf]: [main/SPEC.md](https://github.com/GoogleCloudPlatform/open-knowledge-format/blob/main/SPEC.md)
