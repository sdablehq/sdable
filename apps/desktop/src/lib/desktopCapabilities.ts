interface DesktopCapabilities {
  overlayTitleBar: boolean;
  nativePermissionMode: "systemSettings" | "connection" | "unavailable";
}

export function desktopCapabilities(): Readonly<DesktopCapabilities> {
  const shell = globalThis as typeof globalThis & { __SDABLE_DESKTOP_CAPABILITIES__?: DesktopCapabilities };
  return shell.__SDABLE_DESKTOP_CAPABILITIES__ ?? { overlayTitleBar: false, nativePermissionMode: "unavailable" };
}
