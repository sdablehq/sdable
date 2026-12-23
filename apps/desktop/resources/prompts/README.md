# Sdable Prompts

This directory is the developer-owned source for natural-language instructions
that Sdable injects into governed Agent turns. Prompt prose lives here so it can
be reviewed and improved independently from Rust and TypeScript control flow.

`manifest.json` is the only runtime entry point. Its paths are relative to this
directory. The desktop app bundles this directory as an application resource,
loads every required file at startup, and fails closed when the manifest or a
required prompt is missing.

## Ownership boundary

- `session/project-work.md` applies only to unbound Changes discussion and routes explicit work by Spec impact.
- `session/material-reading.md` is injected only when the current Session has
  indexed Sdable materials.
- `session/stages/` contains the built-in instruction for each durable stage.
- `session/features/` contains guidance matched to the SessionFeature set published by the current Turn. `manifest.json` declares the required Feature identities and the prompt for each set; a Turn receives each matching prompt once.
- `session/locales/` controls user-facing output language.
- `session/peer-coordination.md` provides non-authoritative peer awareness.

The following are intentionally not prompt corpus in this directory:

- user-editable stage templates persisted in `stage-prompts.json`;
- localized UI labels and visible Human commands;
- tool names, JSON schemas, and tool descriptions owned by the tool protocol;
- structured `SessionContextEnvelope` facts composed by Core.

Changing these files changes future Agent turns after the app is rebuilt and
restarted. It never changes an existing confirmed Description or lifecycle fact.
