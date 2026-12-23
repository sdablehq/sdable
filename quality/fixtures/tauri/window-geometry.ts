let frame: { width: number; height: number } | undefined;
let origin = { x: 0, y: 0 };

export function windowGeometry(command: string, args?: unknown): unknown {
  // Match the physical coordinates after the native IPC serialization step.
  const value = command === "plugin:window|set_size" || command === "plugin:window|set_position"
    ? JSON.parse(JSON.stringify(args ?? {})).value?.Physical as Record<string, number> | undefined
    : undefined;
  const size = { width: window.innerWidth, height: window.innerHeight };
  switch (command) {
    case "plugin:window|current_monitor":
      return {
        name: "fixture",
        scaleFactor: 1,
        position: { x: 0, y: 0 },
        size,
        workArea: { position: { x: 0, y: 0 }, size },
      };
    case "plugin:window|set_size":
      if (value && value.width && value.height) frame = { width: value.width, height: value.height };
      return null;
    case "plugin:window|set_position":
      if (value && value.x != null && value.y != null) origin = { x: value.x, y: value.y };
      return null;
    case "plugin:window|inner_size":
    case "plugin:window|outer_size":
      return frame ?? size;
    case "plugin:window|outer_position":
      return origin;
    case "plugin:window|is_fullscreen":
    case "plugin:window|is_maximized":
      return false;
    default:
      return null;
  }
}
