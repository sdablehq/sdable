import { basename } from "node:path";

const driver = ["cua-driver"];
export const windowsDriverFiles = [
  "cua-driver.exe", "cua-driver-uia.exe", "cua-cursor-theme.exe", "cua_driver_sdk.dll", "cua_driver_node_runtime.node",
];
const nativeNames = new Set([...driver, ...windowsDriverFiles, "libcua_driver_sdk.dylib", "cua-distribution.json"]);

export function excludeEmbeddedComponents(paths: readonly string[]) {
  for (const path of paths) {
    const name = basename(path.replaceAll("\\", "/")).toLowerCase();
    if (/^vmlinux(?:$|[-.])/.test(name) || /^(?:kata-static-.*|[0-9a-f]{64})\.tar\.zst$/.test(name) || name.endsWith(".gguf") || name === "tilt" || name === "tilt.exe") {
      throw new Error("Managed components must be installed by the Host: " + path);
    }
    if (nativeNames.has(name)) {
      throw new Error("CUA must be installed by the Host: " + path);
    }
  }
}

export function checkCuaMaterials(paths: readonly string[], platform: string) {
  const windows = platform === "win32-x64";
  if (!windows && platform !== "darwin-arm64") throw new Error("Unsupported CUA target");
  const binding = windows ? "win32-x64-msvc" : "darwin-arm64";
  const sdk = "node_modules/@trycua/cua-driver-" + binding + "/";
  const required = [
    sdk + "cua_driver_node_runtime.node", sdk + (windows ? "cua_driver_sdk.dll" : "libcua_driver_sdk.dylib"),
  ].map(name => "preview-tauri/" + name);
  const files = new Set(paths);
  for (const name of required) {
    if (!files.has(name)) throw new Error("Missing CUA material: " + name);
  }
  excludeEmbeddedComponents(paths.filter(path => !required.includes(path)));
}
