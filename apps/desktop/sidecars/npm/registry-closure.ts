export function registryContainsUrl(registry: string, value: string): boolean {
  try {
    const configured = new URL(registry);
    const source = new URL(value);
    if (!configured.pathname.endsWith("/")) configured.pathname += "/";
    return ["http:", "https:"].includes(configured.protocol) &&
      !configured.username && !configured.password && !configured.hash && !configured.search &&
      !source.username && !source.password && !source.hash &&
      source.origin === configured.origin && source.pathname.startsWith(configured.pathname);
  } catch { return false; }
}
