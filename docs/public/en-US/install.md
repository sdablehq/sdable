---
type: Installation Guide
title: Install, update and roll back Sdable
description: Install the Apple Silicon app and protect project data when upgrading from the source preview.
tags: [sdable, installation, backup]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
---

[简体中文](../install.md) · [Documentation](index.md)

# Install on an Apple Silicon Mac

The current version requires **macOS 14 Sonoma or later on Apple Silicon**. Check About This Mac in the Apple menu. On macOS 13 or earlier, upgrade macOS before replacing the installed app.

1. Open [Releases](https://github.com/sdablehq/sdable/releases/latest). Download the file ending in `_aarch64.dmg` under Assets. The source archives are for developers.
2. Optionally run `shasum -a 256` followed by the downloaded file path. Compare the entire result with the SHA-256 on that release. If it differs, stop and download the file again.
3. Open the signed, Apple-notarized image. Drag **Sdable** into **Applications**, eject the image and launch the installed copy.
4. Add a local Git project. Sdable supplies Git and OpenSpec. Install Node.js 22.20.0 or newer separately for OpenSpec operations. Select the executable if detection fails. Configure an agent when you want to run a session.

# Language

Starting in 0.2.1, the project list and first-use guide share one language. A saved choice takes priority. Without one, a Chinese system language selects Simplified Chinese and any other language selects English. Change it in the guide or in **Settings → General**.

# Update safely

Install 0.2.3 or later manually once. Use Settings → About to review, download and install subsequent updates when you are ready to restart. Before opening a project from **0.1.0**, quit Sdable, back up your repository including uncommitted work, and make a separate, private copy of the entire `~/Library/Application Support/com.sdable.desktop/` folder if you use the standard production location. Keep any data stored elsewhere with its corresponding project. Check that the backup is readable. A Git clone alone omits local sessions and databases.

The first open upgrades old projects to database layout 18. Versions 0.2.0 and 0.2.1 use the same layout. Replace the app in Applications and confirm its version in **Settings → About**. Reopen a project and check its contents.

To return to the source preview, quit the app and preserve a separate copy of your latest state. Use the old build with the matching **pre-upgrade** backup. An older build cannot read the upgraded database. Restoring a backup omits later edits. Never post backup files in an issue.

[App changelog](../../../apps/desktop/CHANGELOG.md) · [Build from source](../../../README.md#build-from-source)
