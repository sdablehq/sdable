import { withoutUpdaterCredentials } from "./update-environment.ts";
import { test, expect } from "vitest";
import { signingConfiguration, verifyWindowsInstaller, verifyX64Image } from "./windows-release.ts";

test("Windows production requires a pinned signer and a secure timestamp service", () => {
  expect(() => signingConfiguration({})).toThrow(/pinned/);
  const env = { SDABLE_WINDOWS_SIGNER_THUMBPRINT: "a".repeat(40), SDABLE_WINDOWS_TIMESTAMP_URL: "https://timestamp.example.org" };
  expect(signingConfiguration(env).digestAlgorithm).toBe("sha256");
  expect(() => signingConfiguration({ ...env, SDABLE_WINDOWS_TIMESTAMP_URL: "http://timestamp.example.org" })).toThrow();
  expect(() => signingConfiguration({ ...env, SDABLE_WINDOWS_TIMESTAMP_URL: "https://timestamp.example.org/?access=example" })).toThrow();
  expect(() => verifyWindowsInstaller("Sdable_1.0.0_x64-setup.exe", "2.0.0")).toThrow();
});

test("the installer filename cannot substitute for PE payload architecture", () => {
  const data = Buffer.alloc(128);
  expect(() => verifyX64Image(data)).toThrow();
  data.writeUInt16LE(0x5a4d);
  data.writeUInt32LE(64, 60);
  data.writeUInt32LE(0x4550, 64);
  data.writeUInt16LE(0x20b, 88);
  for (const machine of [0x14c, 0xaa64]) {
    data.writeUInt16LE(machine, 68);
    expect(() => verifyX64Image(data)).toThrow(/x64/);
  }
  data.writeUInt16LE(0x8664, 68);
  verifyX64Image(data);
  expect(() => verifyX64Image(data.subarray(0, 89))).toThrow();
});

test("build, inspection and verification tools never inherit updater credentials", () => {
  const env = { TAURI_SIGNING_PRIVATE_KEY: "test", Tauri_Signing_Private_Key_Path: "test", PATH: "tools" };
  expect(withoutUpdaterCredentials(env)).toEqual({ PATH: "tools" });
});
