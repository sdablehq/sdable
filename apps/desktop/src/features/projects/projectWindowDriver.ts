import { currentMonitor, getCurrentWindow, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";
import type { ProjectWindowDriver } from "./projectWindowLayout";

export function projectWindowDriver(): ProjectWindowDriver {
  const native = getCurrentWindow();
  return {
    isFullscreen: () => native.isFullscreen(),
    setFullscreen: value => native.setFullscreen(value),
    isMaximized: () => native.isMaximized(),
    unmaximize: () => native.unmaximize(),
    read: async () => {
      const [monitor, inner, outer, position] = await Promise.all([currentMonitor(), native.innerSize(), native.outerSize(), native.outerPosition()]);
      if (!monitor) throw new Error("无法读取主窗口所在显示器的工作区");
      return { scale: monitor.scaleFactor, workArea: { ...monitor.workArea.position, ...monitor.workArea.size }, inner, outer, position };
    },
    setMinimum: size => native.setMinSize(new PhysicalSize(size.width, size.height)),
    setSize: size => native.setSize(new PhysicalSize(size.width, size.height)),
    setPosition: point => native.setPosition(new PhysicalPosition(point.x, point.y)),
    settle: () => new Promise(resolve => setTimeout(resolve, 30)),
  };
}
