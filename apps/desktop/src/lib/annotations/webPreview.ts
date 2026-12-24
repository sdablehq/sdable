import { projection, webAnchor, type AnnotationCapture, type Area, type Projection, type WebAnchor } from "./capture";

function connect(frame: HTMLIFrameElement | null | undefined, request: object) {
  try {
    const inner = frame?.contentWindow?.[0];
    if (!inner) return;
    const { port1, port2 } = new MessageChannel();
    inner.postMessage(request, "*", [port2]);
    return port1;
  } catch {
    return;
  }
}

export async function captureWebArea(
  surface: HTMLElement | null,
  entry: string,
  area: Area,
): Promise<AnnotationCapture> {
  const capturedAt = Date.now();
  const port = connect(surface?.querySelector("iframe"), { type: "sdable-capture", area });
  if (!port) return { entry, area, capturedAt };
  const anchor = await new Promise<WebAnchor | undefined>((resolve) => {
    const timer = setTimeout(() => finish(undefined), 500);
    const finish = (value?: WebAnchor) => {
      clearTimeout(timer);
      port.close();
      resolve(value);
    };
    port.onmessage = ({ data }) => finish(webAnchor.safeParse(data).data);
    port.onmessageerror = () => finish();
  });
  return { entry, area, capturedAt, anchor };
}

export function observeWebAreas(
  surface: HTMLElement,
  anchors: WebAnchor[],
  display: (regions: (Area | null)[]) => void,
) {
  let dispose: (() => void) | undefined;
  function attach() {
    dispose?.();
    display([]);
    const frame = surface.querySelector("iframe");
    if (!frame) return;
    const port = connect(frame, { type: "sdable-watch", anchors });
    if (!port) return;

    let latest: Projection | undefined;
    function draw() {
      if (!latest || !frame?.isConnected) return;
      const rect = frame.getBoundingClientRect();
      const parent = surface.getBoundingClientRect();
      if (!rect.width || !rect.height || latest.width !== frame.clientWidth || latest.height !== frame.clientHeight) {
        display([]);
        return;
      }
      const scaleX = rect.width / latest.width;
      const scaleY = rect.height / latest.height;
      const { width, height } = latest;
      display(
        latest.regions.map((area) => {
          if (!area) return null;
          const x = area.x + area.width / 2;
          const y = area.y + area.height / 2;
          if (x < 0 || x >= width || y < 0 || y >= height) return null;
          return {
            x: rect.left - parent.left + area.x * scaleX,
            y: rect.top - parent.top + area.y * scaleY,
            width: area.width * scaleX,
            height: area.height * scaleY,
          };
        }),
      );
    }
    port.onmessage = ({ data }) => {
      latest =
        Array.isArray(data?.regions) && data.regions.length === anchors.length
          ? projection.safeParse(data).data
          : undefined;
      if (!latest) return display([]);
      draw();
    };
    const resize = new ResizeObserver(draw);
    resize.observe(surface);
    resize.observe(frame);
    const fit = new MutationObserver(draw);
    if (frame.parentElement)
      fit.observe(frame.parentElement, { attributes: true, attributeFilter: ["style", "data-fixed"] });
    dispose = () => {
      resize.disconnect();
      fit.disconnect();
      port.onmessage = null;
      port.postMessage("stop");
      port.close();
    };
  }
  surface.addEventListener("load", attach, true);
  attach();
  return () => {
    surface.removeEventListener("load", attach, true);
    dispose?.();
  };
}
