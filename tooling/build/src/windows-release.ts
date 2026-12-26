import { withoutUpdaterCredentials } from "./update-environment.ts";
import { execFileSync } from "node:child_process";
import { lstatSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, isAbsolute, join, resolve } from "node:path";

export function signingConfiguration(env: NodeJS.ProcessEnv) {
  const certificateThumbprint = env.SDABLE_WINDOWS_SIGNER_THUMBPRINT?.toUpperCase();
  if (!certificateThumbprint || !/^[0-9A-F]{40}$/.test(certificateThumbprint)) {
    throw new Error("Windows release requires a pinned signing certificate");
  }
  let timestampUrl: URL;
  try { timestampUrl = new URL(env.SDABLE_WINDOWS_TIMESTAMP_URL ?? ""); }
  catch { throw new Error("Invalid Windows timestamp URL"); }
  if (timestampUrl.protocol !== "https:" || timestampUrl.username || timestampUrl.password || timestampUrl.search || timestampUrl.hash) {
    throw new Error("Invalid Windows timestamp URL");
  }
  return { certificateThumbprint, timestampUrl: timestampUrl.href, digestAlgorithm: "sha256", tsp: true };
}

export function verifyX64Image(binary: Buffer) {
  if (binary.length < 64 || binary.readUInt16LE(0) !== 0x5a4d) throw new Error("Expected MZ header");
  const offset = binary.readUInt32LE(60);
  if (offset < 64 || offset + 26 > binary.length || binary.readUInt32LE(offset) !== 0x4550 ||
      binary.readUInt16LE(offset + 4) !== 0x8664 || binary.readUInt16LE(offset + 24) !== 0x20b) {
    throw new Error("Expected Windows x64 PE32+ payload");
  }
}

function signedFile(path: string, thumbprint: string, version?: string) {
  const root = process.env.SystemRoot;
  if (!root || !isAbsolute(root)) throw new Error("Missing Windows system directory");
  const script = [
    "$ErrorActionPreference='Stop'",
    "$s=Get-AuthenticodeSignature -LiteralPath $env:SDABLE_CHECK_FILE",
    "if ($s.Status -ne 'Valid' -or $null -eq $s.TimeStamperCertificate -or $s.SignerCertificate.Thumbprint -ne $env:SDABLE_CHECK_CERT) { exit 1 }",
    "if ($env:SDABLE_CHECK_VERSION -and (Get-Item -LiteralPath $env:SDABLE_CHECK_FILE).VersionInfo.ProductVersion -ne $env:SDABLE_CHECK_VERSION) { exit 2 }",
  ].join("\n");
  execFileSync(join(root, "System32/WindowsPowerShell/v1.0/powershell.exe"),
    ["-NoProfile", "-NonInteractive", "-Command", script], {
      env: { ...withoutUpdaterCredentials(), SDABLE_CHECK_FILE: resolve(path), SDABLE_CHECK_CERT: thumbprint, SDABLE_CHECK_VERSION: version ?? "" },
      stdio: "ignore", windowsHide: true, timeout: 90000,
    });
}

// The NSIS bootstrap executable may be x86 even for a 64-bit distribution.
// Inspect the actual desktop payload without executing the installer.
export function inspectNsisPayload(installer: string, inspect: (path: string) => void) {
  const programFiles = process.env.ProgramFiles;
  if (process.platform !== "win32" || !programFiles || !isAbsolute(programFiles)) throw new Error("Windows inspection required");
  const directory = mkdtempSync(join(tmpdir(), "sdable-payload-"));
  try {
    execFileSync(join(programFiles, "7-Zip/7z.exe"), [
      "e", "-y", "-o" + directory, resolve(installer), "sdable-desktop.exe",
    ], { env: withoutUpdaterCredentials(), timeout: 90000, windowsHide: true, stdio: "ignore" });
    const binary = join(directory, "sdable-desktop.exe");
    if (!lstatSync(binary).isFile()) throw new Error("Missing Windows desktop payload");
    verifyX64Image(readFileSync(binary));
    inspect(binary);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

export function verifyWindowsInstaller(installer: string, version: string) {
  if (process.platform !== "win32" || process.arch !== "x64" ||
      !basename(installer).endsWith("_" + version + "_x64-setup.exe") || !lstatSync(installer).isFile()) {
    throw new Error("Expected native Windows x64 NSIS release for the requested version");
  }
  const { certificateThumbprint } = signingConfiguration(process.env);
  signedFile(installer, certificateThumbprint);
  inspectNsisPayload(installer, binary => signedFile(binary, certificateThumbprint, version));
}
