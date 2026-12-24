import { expect, test, vi } from "vitest";
import { desktopTarget, nativeBuildTarget, requireUpdateAsset } from "./desktop-target.ts";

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
  requireUpdateAsset("windows-x86_64", "App.msi");
  requireUpdateAsset("windows-x86_64", "App-setup.exe");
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
