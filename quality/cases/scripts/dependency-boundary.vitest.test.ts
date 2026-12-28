import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { expect, test } from "vitest";
import { inspectDependencyBoundary, invalidDeclarations } from "../../checks/check-dependency-boundary.ts";
import { scopes } from "../../config/dependency-scopes.ts";
import { rustBoundary } from "../../checks/rust-boundary.ts";
import { typescriptBoundary } from "../../checks/typescript-boundary.ts";

function inspect(check: (root: string, files: string[]) => string[], files: Record<string, string>) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), "dependency-boundary-")));
  try {
    for (const [file, content] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), content);
    }
    return check(root, Object.keys(files)).join("\n");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("a dependency declaration cannot override the layers or reverse Core and Host", () => {
  const issues = invalidDeclarations({
    "crates/engine": [0, "core/shared"],
    "core/shared": [1, "core/example"],
    "core/example": [2, "host/context", "core/shared"],
    "host/context": [2, "core/example"],
    "crates/sdable-core": [2, "apps/desktop/host"],
    "apps/desktop/host": [2, "crates/sdable-core"],
  });
  expect(issues).toHaveLength(4);
  expect(issues.join("\n")).toContain("core/example -> host/context");
  expect(issues.join("\n")).toContain("crates/sdable-core -> apps/desktop/host");
});

test("a nested domain gets its own permissions by registration alone", () => {
  const nested = "ui/features/exploration/future";
  const files = {
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "apps/desktop/src/features/exploration/future/reader.ts": 'import "../bridge";',
    "apps/desktop/src/features/exploration/bridge.ts": 'import "./future/reader";',
  };
  expect(inspect(typescriptBoundary, files)).toBe("");
  try {
    scopes[nested] = [0];
    const issues = inspect(typescriptBoundary, files);
    expect(issues).toContain(`${nested} -> ui/features/exploration`);
    expect(issues).toContain(`ui/features/exploration -> ${nested}`);
  } finally {
    delete scopes[nested];
  }
});

test("low-level modules reject former dependencies on application code", { timeout: 30_000 }, () => {
  const sources = inspect(rustBoundary, {
    "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["crates/*", "apps/desktop/host"]',
    "crates/sdable-core/Cargo.toml": '[package]\nname = "sdable-core"\nversion = "0.1.0"',
    "crates/sdable-core/src/lib.rs": "",
    "crates/sdable-core/src/command_execution.rs": "use crate::error::ErrorInput;",
    "crates/sdable-core/src/command_execution/fixture.rs": "#![cfg(test)]\nuse crate::authority::AttemptId;",
    "crates/sdable-core/src/command_execution/platform.rs": "#![cfg(any(test,windows))]\nuse crate::authority::AttemptId;",
    "crates/sdable-core/src/diagnostics.rs": "use crate::authority::AuthorityError;",
    "crates/sdable-core/src/git_material.rs": "use crate::error::diagnostic_contract::DiagnosticEnvelope;",
    "crates/sdable-core/src/managed_storage.rs": "use crate::error::ErrorInput;",
    "crates/sdable-core/src/node_runtime.rs": "use crate::configuration_storage::ConfigurationIdentity;",
    "apps/desktop/host/src/process_observation.rs": "use sdable_core::error::ErrorInput;",
    "crates/sdable-core/src/node_runtime/probe.rs": "use crate::configuration_storage::ConfigurationIdentity;",
    "crates/sdable-core/src/material_references.rs": "use crate::authority::ChangeId;",
    "apps/desktop/host/Cargo.toml": '[package]\nname = "sdable-desktop"\nversion = "0.1.0"',
    "apps/desktop/host/src/lib.rs": "",
    "apps/desktop/host/src/preview_capture_files.rs": "use sdable_core::{authority::AttemptId, runtime::RuntimeStore};",
  });
  expect(sources).not.toContain("fixture.rs");
  expect(sources).toContain("platform.rs: core/command_execution -> core/authority");
  expect(sources).toContain("core/command_execution -> core/error");
  expect(sources).toContain("core/diagnostics -> core/authority");
  expect(sources).toContain("core/git_material -> core/error");
  expect(sources).toContain("core/managed_storage -> core/error");
  expect(sources).toContain("core/node_runtime -> core/configuration_storage");
  expect(sources).toContain("host/process_observation -> core/error");
  expect(sources).toContain("core/node_runtime/probe -> core/configuration_storage");
  expect(sources).toContain("core/material_references -> core/authority");
  expect(sources).toContain("host/preview_capture_files -> core/authority");
  expect(sources).toContain("host/preview_capture_files -> core/runtime");
});

test("desktop branding uses the shared artwork and palette without coupling assets to the app", () => {
  const issues = inspect(typescriptBoundary, {
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "assets/brand/package.json": '{"name":"@sdable/brand"}',
    "apps/desktop/src/components/ui/BrandLockup.tsx": 'import { mark } from "@sdable/brand/lockup.ts";',
    "apps/desktop/src/features/projects/ProjectLibrary.tsx": 'import { brandColors } from "@sdable/brand/lockup.ts";',
    "assets/brand/lockup.ts": 'import "@desktop/components/ui/BrandLockup";',
  });
  expect(issues).toBe("assets/brand/lockup.ts: assets/brand -> ui/components via @desktop/components/ui/BrandLockup");
});

test("packaging and UI cannot return to the previous cross-application imports", () => {
  const issues = inspect(typescriptBoundary, {
    "tooling/build/package.json": '{"name":"@sdable/build-tools"}',
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "tooling/build/src/connector-catalog-compatibility.ts":
      'import "../../../apps/desktop/sidecars/npm/registry-operation.ts";',
    "apps/desktop/src/lib/errorCatalog.ts":
      'import "../../../../crates/sdable-core/src/error/catalog.json";',
  });
  expect(issues).toContain("tooling/build -> apps/desktop");
  expect(issues).toContain("ui/lib -> core/error");
});

test("workspace dependencies follow declared layers and module edges", { timeout: 90_000 }, () => {
  expect(inspectDependencyBoundary()).toEqual([]);
});

test("Cargo reports optional, renamed, development and platform build dependencies before compilation", { timeout: 30_000 }, () => {
  const issues = inspect(rustBoundary, {
    "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["crates/*", "apps/desktop/host"]',
    "crates/worktree-git/Cargo.toml": `[package]
name = "worktree-git"
version = "0.1.0"
[dependencies]
engine = { package = "sdable-core", path = "../sdable-core", optional = true }
[target.'cfg(windows)'.build-dependencies]
shell = { package = "sdable-desktop", path = "../../apps/desktop/host" }
[dev-dependencies]
sdable-desktop = { path = "../../apps/desktop/host" }`,
    "crates/worktree-git/src/lib.rs": 'use engine::{authority::ChangeId as Key, session::SessionId};',
    "crates/sdable-core/Cargo.toml": '[package]\nname = "sdable-core"\nversion = "0.1.0"',
    "crates/sdable-core/src/lib.rs": "mod discovery {}",
    "crates/sdable-core/src/experiment.rs": "use crate::{authority::AttemptId, error::ErrorInput};",
    "crates/sdable-core/src/runtime_instance.rs": "use crate::authority::{AttemptId, ChangeId};",
    "crates/sdable-core/src/node_runtime/new.rs": "type Data = crate::runtime_instance::RuntimeTarget;",
    "crates/sdable-core/src/command_execution.rs": 'const TEXT: &str = "use crate::authority::ChangeId";',
    "apps/desktop/host/Cargo.toml": '[package]\nname = "sdable-desktop"\nversion = "0.1.0"',
    "apps/desktop/host/src/lib.rs": "",
    "apps/desktop/host/src/discovery/mod.rs": "",
    "crates/future/Cargo.toml": '[package]\nname = "future"\nversion = "0.1.0"',
    "crates/future/src/lib.rs": "",
  });
  expect(issues).toContain("crates/worktree-git/Cargo.toml: crates/worktree-git -> crates/sdable-core via normal sdable-core as engine");
  expect(issues).toContain("build sdable-desktop as shell cfg(windows)");
  expect(issues).toContain("dev sdable-desktop");
  expect(issues).toContain("engine::authority::ChangeId");
  expect(issues).toContain("engine::session::SessionId");
  expect(issues).toContain("unclassified scope crates/future");
  expect(issues).toContain("unclassified scope core/discovery");
  expect(issues).toContain("unclassified scope host/discovery");
  expect(issues).toContain("experiment.rs: core/experiment -> core/authority via crate::authority::AttemptId");
  expect(issues).toContain("runtime_instance.rs: core/runtime_instance -> core/authority via crate::authority::ChangeId");
  expect(issues).toContain("runtime_instance.rs: core/runtime_instance -> core/authority via crate::authority::AttemptId");
  expect(issues).toContain("new.rs: core/node_runtime -> core/runtime_instance");
  expect(issues).not.toContain("command_execution.rs");
  expect(issues).not.toContain("ErrorInput");
});

test("TS checks package declarations, new domains and individual static imports without matching prose", () => {
  const issues = inspect(typescriptBoundary, {
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "apps/desktop/src/features/future/view.tsx": "export const view = <div />;",
    "apps/desktop/src/features/exploration/bridge.ts": 'export * from "../definition/model";',
    "packages/future/package.json": '{"name":"future"}',
    "packages/node-operations/package.json": '{"name":"@sdable/node-operations","devDependencies":{"shell":"workspace:@sdable/desktop@*"}}',
    "packages/node-operations/tsconfig.json": '{"compilerOptions":{"paths":{"@app/*":["../../apps/desktop/src/*"]}}}',
    "packages/node-operations/src/bridge.ts": `
      import type { State } from "@sdable/desktop/types";
      export { v } from "../../../apps/desktop/src/features/chat/data";
      type T = import("@desktop/features/evidence/data").T;
      const y = require("@sdable/desktop/plugin");
      const z = import("@sdable/desktop/lazy");
      const text = 'require("@sdable/desktop/fiction")';
      /* import "@sdable/desktop/fake"; */
    `,
    "packages/node-operations/src/again.ts": 'import "@sdable/desktop/types";',
  });
  expect(issues).toContain("unclassified scope packages/future");
  expect(issues).toContain("unclassified scope ui/features/future");
  expect(issues).toContain("ui/features/exploration -> ui/features/definition");
  expect(issues).toContain("@app/* -> ../../apps/desktop/src/*");
  expect(issues).toContain("shell workspace:@sdable/desktop@*");
  expect(issues).toContain("bridge.ts: packages/node-operations -> apps/desktop via @sdable/desktop/types");
  expect(issues).toContain("again.ts: packages/node-operations -> apps/desktop via @sdable/desktop/types");
  for (const target of ["ui/features/chat", "ui/features/evidence", "/plugin", "/lazy"]) expect(issues).toContain(target);
  expect(issues).not.toContain("fiction");
  expect(issues).not.toContain("fake");
});

test("portable Rust domains reject native paths and target branches even on the other host", { timeout: 30_000 }, () => {
  const issues = inspect(rustBoundary, {
    "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["crates/*"]',
    "crates/sdable-core/Cargo.toml": '[package]\nname = "sdable-core"\nversion = "0.1.0"',
    "crates/sdable-core/src/lib.rs": "mod session;",
    "crates/sdable-core/src/project_storage.rs": "use libc::statvfs;",
    "crates/sdable-core/src/session.rs": "#[cfg(not(unix))] use std::os::windows::ffi::OsStrExt as Wide;",
    "crates/node-runtime-probe/Cargo.toml": '[package]\nname = "node-runtime-probe"\nversion = "0.1.0"',
    "crates/node-runtime-probe/src/lib.rs": "mod platform; const WIN: bool = cfg!(windows);",
    "crates/node-runtime-probe/src/platform/mod.rs": "#[cfg(unix)] use std::os::unix::fs::PermissionsExt;",
    "crates/sdable-core/src/experiment.rs": 'const TEXT: &str = "cfg!(windows)";',
    "crates/sdable-core/src/openspec.rs": '#[cfg_attr(target_os = "windows", inline)] fn f() {}',
  });
  expect(issues).toContain("native dependency in core/session via std::os::windows::ffi::OsStrExt");
  expect(issues).toContain("native dependency in core/project_storage via libc::statvfs");
  expect(issues).toContain("platform cfg outside native adapter in core/session");
  expect(issues).toContain("platform cfg outside native adapter in core/openspec");
  expect(issues).toContain("platform cfg outside native adapter in crates/node-runtime-probe");
  expect(issues).not.toContain("platform/mod.rs");
  expect(issues).not.toContain("experiment.rs");
});

test("features consume capabilities without directly detecting the platform", () => {
  const issues = inspect(typescriptBoundary, {
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "apps/desktop/src/features/chat/view.tsx": 'const os = navigator["platform"] || process.platform; import("node:os");',
    "apps/desktop/src/features/chat/other.ts": 'const example = "navigator.userAgent";',
  });
  for (const name of ["navigator.platform", "process.platform", "node:os"]) {
    expect(issues).toContain("direct platform access in ui/features/chat via " + name);
  }
  expect(issues).not.toContain("other.ts");
});

test("only the process owner may activate a suspended child", { timeout: 30000 }, () => {
  const issues = inspect(rustBoundary, {
    "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["apps/desktop/host"]',
    "apps/desktop/host/Cargo.toml": '[package]\nname = "sdable-desktop"\nversion = "0.1.0"',
    "apps/desktop/host/src/lib.rs": "mod resource_owner;",
    "apps/desktop/host/src/resource_owner/leak.rs": "use process_supervisor::bind_suspended as start;",
    "apps/desktop/host/src/control_plane/process/launch.rs": "use process_supervisor::bind_suspended;",
  });
  expect(issues).toContain("leak.rs: native launch outside control_plane/process");
  expect(issues).not.toContain("launch.rs: native launch");
});

test("desktop composition and preview orchestration consume platform capabilities", () => {
  const issues = inspect(typescriptBoundary, {
    "apps/desktop/package.json": '{"name":"@sdable/desktop"}',
    "apps/desktop/src/App.tsx": 'const ua = window.navigator["userAgent"];',
    "apps/desktop/src/lib/env.ts": 'const {platform: host} = navigator;',
    "previews/tauri/package.json": '{"name":"@sdable/preview-tauri"}',
    "previews/tauri/src/provider.ts": 'const os = process.platform; import "./platform.ts";',
    "previews/tauri/src/platform.ts": 'export const os = process.platform; export * from "./provider.ts";',
    "previews/tauri/src/service-adapter.ts": 'import("./windows-status.ts");',
    "previews/web/package.json": '{"name":"@sdable/preview-web"}',
    "previews/web/src/windows-rootless.ts": 'import "./service-entry.ts";',
    "previews/web/src/service-entry.ts": 'import "./windows-rootless.ts"; import "./isolated-browser.ts"; import "./isolated-http.ts"; import "./isolated-host.ts";',
    "previews/web/src/isolated-browser.ts": 'import "./service-entry.ts";',
    "previews/web/src/isolated-new.ts": "export {};",
    "previews/web/src/isolated-http.ts": 'export * from "./service-entry.ts";',
    "previews/web/src/provider.ts": 'import {arch} from "node:process";',
    "apps/desktop/src/lib/alias.ts": 'const {navigator: nav} = window; const ua = nav.userAgent;',
  });
  expect(issues).toContain("App.tsx: direct platform access");
  expect(issues).toContain("env.ts: direct platform access");
  expect(issues).toContain("provider.ts: direct platform access");
  expect(issues).not.toContain("platform.ts: direct platform access");
  expect(issues).toContain("tauri/platform -> previews/tauri");
  expect(issues).toContain("previews/tauri -> tauri/windows-status");
  expect(issues).toContain("alias.ts: direct platform access");
  expect(issues).toContain("previews/web via node:process");
  for (const leaf of ["isolated-browser", "isolated-http"]) {
    expect(issues).toContain("previews/web -> web/" + leaf);
    expect(issues).toContain("web/" + leaf + " -> previews/web");
  }
  expect(issues).toContain("unclassified scope web/isolated-new");
  expect(issues).toContain("previews/web -> web/isolated-host");
  expect(issues).toContain("web/windows-rootless -> previews/web");
  expect(issues).toContain("previews/web -> web/windows-rootless");
});

test("credentials and file identity stay behind their owners", {timeout: 30000}, () => {
  const issues = inspect(rustBoundary, {
    "Cargo.toml": '[workspace]\nresolver = "2"\nmembers = ["apps/desktop/host","crates/credential-store"]',
    "crates/credential-store/Cargo.toml": '[package]\nname = "credential-store"\nversion = "0.1.0"',
    "crates/credential-store/src/lib.rs": "pub struct Entry;",
    "apps/desktop/host/Cargo.toml": '[package]\nname = "sdable-desktop"\nversion = "0.1.0"\n[dependencies]\nvault = {package="credential-store",path="../../../crates/credential-store"}',
    "apps/desktop/host/src/lib.rs": "mod agents;",
    "apps/desktop/host/src/agents/adapter_process.rs": "use vault::Entry as Secret;",
    "apps/desktop/host/src/agents/adapter_process/credentials.rs": "use vault::Entry;",
    "apps/desktop/host/src/commands/native_preview.rs": `fn read() {
      crate::command_error_scope!("read", async {
        #[cfg(windows)] use std::os::windows::fs::OpenOptionsExt;
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/preview-contracts/src/native-tools.json"))
      })
    }`,
    "apps/desktop/host/src/commands/project/project_semantics_registry/project_vision.rs": "#[cfg(unix)] use std::os::unix::fs::OpenOptionsExt;",
  });
  expect(issues).toContain("host/agents -> crates/credential-store via vault::Entry");
  expect(issues).not.toContain("credentials.rs:");
  expect(issues).toContain("project_vision.rs: native dependency");
  expect(issues).toContain("native_preview.rs: native dependency");
  expect(issues).toContain("native_preview.rs: platform cfg");
  expect(issues).toContain("native_preview.rs: use native_preview::capabilities::tools");
});
