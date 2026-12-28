import { expect, test, vi } from "vitest";
import { desktopTarget, nativeBuildTarget, requirePreviewArchive, requirePreviewTarget, requireUpdateAsset } from "./desktop-target.ts";

test("Node host identity maps to Cargo, delivery and updater consistently", () => {
  const mac = desktopTarget("darwin", "arm64");
  const windows = desktopTarget("win32", "x64");
  expect(mac.triple).toBe("aarch64-apple-darwin");
  expect(windows.triple).toBe("x86_64-pc-windows-msvc");
  for (const target of [mac, windows]) {
    expect(target.updater).toBe(target.platform + "-" + target.arch);
  }
  expect([mac.suffix, windows.suffix]).toEqual(["", ".exe"]);
  expect([mac.resourceDirectory, windows.resourceDirectory]).toEqual(["Contents/Resources", "."]);
  for (const os of ["windows", "darwin", "win32"]) {
    expect(() => desktopTarget(os, "x86_64")).toThrow(/Unsupported/);
  }
  expect(() => desktopTarget("win32", "arm64")).toThrow(/Unsupported/);
});

test("updates retain existing Intel Mac assets and reject cross-platform material", () => {
  requireUpdateAsset("darwin-x86_64", "App.app.tar.gz");
  requireUpdateAsset("windows-x86_64", "App_1.0.0_x64-setup.exe");
  for (const file of ["App.msi", "App.exe", "App_1.0.0_arm64-setup.exe"]) {
    expect(() => requireUpdateAsset("windows-x86_64", file)).toThrow();
  }
  expect(() => requireUpdateAsset("windows-x86_64", "App.app.tar.gz")).toThrow();
  expect(() => requireUpdateAsset("darwin-aarch64", "App.exe")).toThrow();
  expect(() => requireUpdateAsset("linux-x86_64", "App.exe")).toThrow();
});

test("a cross-target build cannot stage native materials", () => {
  vi.stubEnv("CARGO_BUILD_TARGET", "unknown-target");
  try {
    expect(() => nativeBuildTarget()).toThrow(/Native desktop build|Unsupported desktop target/);
  } finally {
    vi.unstubAllEnvs();
  }
});

test("Windows package managers use an argument vector without command shell interpretation", async () => {
  const { buildCommand } = await import("./package-manager.ts");
  const { mkdirSync, mkdtempSync, writeFileSync, rmSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const root = mkdtempSync(join(tmpdir(), "manager path "));
  try {
    const script = join(root, "pnpm.cjs");
    writeFileSync(script, "");
    const args = ["exec", "hello world", "&", "a=b", "中文", "%PATH%"];
    expect(buildCommand("pnpm", args, { npm_execpath: script }, "win32"))
      .toEqual({ command: process.execPath, args: [script, ...args] });
    const bin = join(root, "node_modules", "pnpm", "bin");
    mkdirSync(bin, { recursive: true });
    const module = join(bin, "pnpm.mjs");
    writeFileSync(module, "");
    const node = process.execPath;
    try {
      process.execPath = join(root, "node.exe");
      expect(buildCommand("pnpm", args, { Path: root }, "win32"))
        .toEqual({ command: process.execPath, args: [module, ...args] });
    } finally { process.execPath = node; }
    expect(buildCommand("git", args, {}, "win32")).toEqual({ command: "git", args });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("Preview publication requires a supported runtime on the named target", () => {
  requirePreviewTarget("web", "windows", "x86_64");
  requirePreviewTarget("web", "darwin", "aarch64");
  requirePreviewTarget("tauri", "darwin", "aarch64");
  requirePreviewArchive("tauri", "windows", "x86_64", "test");
  expect(() => requirePreviewArchive("tauri", "windows", "x86_64", "production")).toThrow();
  expect(() => requirePreviewArchive("tauri", "windows", "aarch64", "test")).toThrow();
  expect(() => requirePreviewTarget("web", "windows", "aarch64")).toThrow();
  expect(() => requirePreviewTarget("tauri", "windows", "x86_64")).toThrow();
});
