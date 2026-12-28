const targets = [
  {
    nodeOS: "darwin", nodeArch: "arm64", triple: "aarch64-apple-darwin",
    platform: "darwin", arch: "aarch64", suffix: "", resourceDirectory: "Contents/Resources",
    updater: "darwin-aarch64", releaseCheck: "archive", archives: [".app.tar.gz"],
  },
  {
    nodeOS: "win32", nodeArch: "x64", triple: "x86_64-pc-windows-msvc",
    platform: "windows", arch: "x86_64", suffix: ".exe", resourceDirectory: ".",
    updater: "windows-x86_64", releaseCheck: "signed-nsis", archives: ["_x64-setup.exe"],
  },
] as const;

// Keep client discovery in sync with the assets accepted by the production feed.
export const productionFeedTarget = "darwin-aarch64";

export function findDesktopTarget(os: string = process.platform, arch: string = process.arch) {
  return targets.find(item => item.nodeOS === os && item.nodeArch === arch);
}

export function desktopTarget(os: string = process.platform, arch: string = process.arch) {
  const target = findDesktopTarget(os, arch);
  if (!target) throw new Error(`Unsupported desktop target: ${os}-${arch}`);
  return target;
}

export function nativeBuildTarget() {
  const target = desktopTarget();
  const requested = process.env.CARGO_BUILD_TARGET;
  if (requested && requested !== target.triple) {
    throw new Error(`Native desktop build targets ${target.triple}, received ${requested}`);
  }
  return target;
}

export function requireUpdateAsset(platform: string, file: string) {
  const extensions = platform === "darwin-x86_64"
    ? [".app.tar.gz"]
    : targets.find(item => item.updater === platform)?.archives;
  if (!extensions || !extensions.some(extension => file.endsWith(extension))) {
    throw new Error(`Invalid updater asset for ${platform}: ${file}`);
  }
}

export function requireUpdaterRelease(platform: string) {
  if (platform === "darwin-x86_64") return "archive";
  const target = targets.find(item => item.updater === platform);
  if (!target) throw new Error("Unknown updater release target");
  return target.releaseCheck;
}

// Windows native Preview can be exercised as a local test archive only.
// Catalog imports and production packaging still use the release matrix.
export function requirePreviewArchive(id: string, platform: string, arch: string, environment: "test" | "production") {
  if (environment === "test" && id === "tauri" && platform === "windows" && arch === "x86_64") return;
  requirePreviewTarget(id, platform, arch);
}

// Existing catalogs can still contain historical targets.
export function requirePreviewTarget(id: string, platform: string, arch: string) {
  const target = targets.find(item => item.platform === platform && item.arch === arch);
  if (!target || (id !== "web" && !(id === "tauri" && target.nodeOS === "darwin"))) {
    throw new Error("Unsupported Preview target: " + [id, platform, arch].join("/"));
  }
}
