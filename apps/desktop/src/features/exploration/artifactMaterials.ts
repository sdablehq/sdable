import type { Material } from "./data";

const media = new Map(
  Object.entries({
    png: "image/png",
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    webp: "image/webp",
    gif: "image/gif",
    svg: "image/svg+xml",
    avif: "image/avif",
    ico: "image/x-icon",
    woff: "font/woff",
    woff2: "font/woff2",
    ttf: "font/ttf",
    otf: "font/otf",
    mp3: "audio/mpeg",
    ogg: "audio/ogg",
    wav: "audio/wav",
    mp4: "video/mp4",
    webm: "video/webm",
  }),
);

function bytes(file: Material) {
  return file.encoding === "base64"
    ? Uint8Array.from(atob(file.content), (char) => char.charCodeAt(0))
    : new TextEncoder().encode(file.content);
}

export function materialSize(file: Material) {
  return file.encoding === "base64" ? file.content.length : new TextEncoder().encode(file.content).byteLength;
}

export function materialText(file: Material) {
  return file.encoding === "base64" ? new TextDecoder("utf8", { fatal: true }).decode(bytes(file)) : file.content;
}

function dataUrl(file: Material, type: string) {
  if (file.encoding === "base64") return "data:" + type + ";base64," + file.content;
  const encoded = bytes(file);
  let binary = "";
  for (let start = 0; start < encoded.length; start += 16384) {
    binary += String.fromCharCode(...encoded.subarray(start, start + 16384));
  }
  return "data:" + type + ";base64," + btoa(binary);
}

export function relativePath(entry: string, reference: string) {
  const path = reference.trim().split(/[?#]/)[0];
  if (!path || path.startsWith("/")) return;
  const parts = entry.split("/").slice(0, -1);
  for (const raw of path.split("/")) {
    let part;
    try {
      part = decodeURIComponent(raw);
    } catch {
      return;
    }
    if (!part || /[\\/:?#\u0000-\u001f]/.test(part)) return;
    if (part === ".") continue;
    if (part === "..") {
      if (!parts.pop()) return;
    } else parts.push(part);
  }
  return parts.join("/");
}

export function packageResources(files: Material[]) {
  const paths = new Map(files.map((file) => [file.path, file]));
  const resolve = (entry: string, ref: string) => paths.get(relativePath(entry, ref) ?? "");
  const resource = (entry: string, ref: string, imageOnly = false) => {
    if (/^data:image\/(?:png|gif|jpe?g|webp|avif|svg\+xml);base64,[\w+/=]+$/i.test(ref)) return ref;
    if (/^data:image\/svg\+xml(?:;charset=utf-8)?,/i.test(ref)) {
      try {
        const svg = decodeURIComponent(ref.slice(ref.indexOf(",") + 1));
        // Keep SVG inside an image URL even if its markup contains CSS quotes.
        if (/^\s*<svg(?:\s|\/?>)/.test(svg)) return dataUrl({ path: "inline.svg", content: svg }, "image/svg+xml");
      } catch {
        return "";
      }
      return "";
    }
    const file = resolve(entry, ref);
    const type = file && media.get(file.path.split(".").pop()!.toLowerCase());
    if (file && type && (!imageOnly || type.startsWith("image/"))) return dataUrl(file, type);
    return "";
  };
  return { resolve, resource };
}

const policy = [
  "default-src 'none'",
  "connect-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
  "frame-src 'none'",
  "object-src 'none'",
  "worker-src 'none'",
  "script-src 'unsafe-inline' data:",
  "style-src 'unsafe-inline' data:",
  "img-src data:",
  "media-src data:",
  "font-src data:",
].join("; ");

export function isolatedPage(entry: string, html: string, files: Material[]) {
  const { resolve, resource } = packageResources(files);
  const css = (path: string, source: string) =>
    source.replace(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^'")]*))\s*\)/gi, (match, double, single, bare) => {
      const ref: string = (double ?? single ?? bare).trim();
      if (ref.startsWith("#")) return match;
      return 'url("' + resource(path, ref) + '")';
    });
  const page = document.implementation.createHTMLDocument("");
  page.documentElement.innerHTML = html;
  page.querySelectorAll("base,meta,iframe,frame,object,embed,portal").forEach((node) => node.remove());
  for (const node of page.querySelectorAll("*")) {
    const tag = node.localName;
    const href = node.getAttribute("href") ?? node.getAttribute("xlink:href") ?? "";
    const src = node.getAttribute("src");
    const poster = node.getAttribute("poster");
    const style = node.getAttribute("style");
    for (const attr of [
      "href",
      "xlink:href",
      "src",
      "srcset",
      "poster",
      "action",
      "formaction",
      "ping",
      "target",
      "autofocus",
      "background",
    ])
      node.removeAttribute(attr);
    if (tag === "style") node.textContent = css(entry, node.textContent ?? "");
    if (style) node.setAttribute("style", css(entry, style));
    if (poster) node.setAttribute("poster", resource(entry, poster, true));
    if (tag === "link") {
      const sheet = resolve(entry, href);
      if (!sheet || node.getAttribute("rel")?.toLowerCase() !== "stylesheet") node.remove();
      else
        node.setAttribute(
          "href",
          dataUrl({ path: sheet.path, content: css(sheet.path, materialText(sheet)) }, "text/css"),
        );
    } else if (tag === "script" && (src !== null || href)) {
      const script = resolve(entry, src ?? href);
      if (script) node.setAttribute("src", dataUrl(script, "text/javascript"));
      else node.remove();
    } else if (src && ["img", "video", "audio", "source", "input"].includes(tag)) {
      const url = resource(entry, src);
      if (url) node.setAttribute("src", url);
    } else if (href.startsWith("#")) node.setAttribute("href", href);
    else if (tag === "image" && href) node.setAttribute("href", resource(entry, href, true));
  }
  const guard =
    '<meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="' +
    policy +
    '"><meta name="referrer" content="no-referrer"><meta http-equiv="x-dns-prefetch-control" content="off">';
  const frame = page.createElement("iframe");
  frame.setAttribute("sandbox", "allow-scripts");
  frame.setAttribute("referrerpolicy", "no-referrer");
  // Only report the structural path under a user-selected point. The page
  // never receives the annotation, session identity, or any host capability.
  const probe = page.createElement("script");
  probe.textContent = `addEventListener("message", event => {
    const {type, x, y} = event.data || {};
    if (type !== "sdable-point" || !event.ports[0]) return;
    let node = document.elementFromPoint(x, y);
    const path = [];
    while (node && path.length < 8) {
      const parent = node.parentElement;
      path.unshift([node.localName, parent ? Array.prototype.indexOf.call(parent.children, node)+1 : 1]);
      node = parent;
    }
    event.ports[0].postMessage([Math.round(scrollX), Math.round(scrollY), path]);
  });`;
  page.head.appendChild(probe);
  frame.srcdoc = "<!doctype html>" + page.documentElement.outerHTML;
  return (
    "<!doctype html>" +
    guard +
    "<style>body{margin:0}iframe{display:block;width:100vw;height:100vh;border:0}</style>" +
    frame.outerHTML
  );
}
