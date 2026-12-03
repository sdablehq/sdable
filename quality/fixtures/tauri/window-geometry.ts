export function windowGeometry(command: string): unknown {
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
    case "plugin:window|inner_size":
    case "plugin:window|outer_size":
      return size;
    case "plugin:window|outer_position":
      return { x: 0, y: 0 };
    case "plugin:window|is_fullscreen":
    case "plugin:window|is_maximized":
      return false;
    default:
      return null;
  }
}
