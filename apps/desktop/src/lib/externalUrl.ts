import { invoke, isDesktopShellAvailable } from "./desktop";
import { reportedOperation } from "./errorReporting";

export function externalWebUrl(href?: string): URL | null {
  if (!href) return null;
  try {
    const url = new URL(href);
    return ["http:", "https:"].includes(url.protocol) && !url.username && !url.password ? url : null;
  } catch { return null; }
}

export async function openExternalUrl(url: URL): Promise<void> {
  if (isDesktopShellAvailable()) await invoke("open_external_url", { url: url.href });
  else await reportedOperation(() => window.open(url.href, "_blank", "noopener,noreferrer"));
}
