export class EnvironmentInputError extends Error {}

export function parseEnvironment(text: unknown): Record<string, string> {
  if (typeof text !== 'string') throw new EnvironmentInputError('环境变量需使用逐行 KEY=VALUE 格式；旧 JSON 配置已失效，请重新填写。');
  const entries: Record<string, string> = {};
  for (const [index, source] of text.split(/\r?\n/).entries()) {
    const line = source.trim();
    if (!line || line.startsWith('#')) continue;
    const match = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/.exec(line);
    if (!match) throw new EnvironmentInputError(`环境变量第 ${index + 1} 行需使用 KEY=VALUE`);
    const [, name, raw = ''] = match;
    if (!name) throw new EnvironmentInputError(`环境变量第 ${index + 1} 行需使用 KEY=VALUE`);
    if (Object.hasOwn(entries, name)) throw new EnvironmentInputError(`环境变量重复：${name}`);
    let value;
    if (raw.startsWith('"') || raw.startsWith("'")) {
      const quote = raw[0];
      let end = 1;
      for (; end < raw.length; end++) {
        if (quote === '"' && raw[end] === '\\') { end++; continue; }
        if (raw[end] === quote) break;
      }
      if (end >= raw.length || !/^\s*(?:#.*)?$/.test(raw.slice(end + 1))) throw new EnvironmentInputError(`环境变量第 ${index + 1} 行引号格式错误`);
      value = raw.slice(1, end);
      if (quote === '"') value = value.replace(/\\([nr"\\])/g, (_, code) => code === 'n' ? '\n' : code === 'r' ? '\r' : code);
    } else value = (raw.split('#', 1)[0] ?? '').trim();
    Object.defineProperty(entries, name, { value, enumerable: true });
  }
  return entries;
}
export function dependencyReference(value: string): { serviceId: string; value: 'url' | 'host' | 'port' } | null {
  const match = /^\$\{services\.([^.{}]+)\.(url|host|port)\}$/.exec(value);
  const serviceId = match?.[1];
  const kind = match?.[2];
  return serviceId && (kind === 'url' || kind === 'host' || kind === 'port') ? { serviceId, value: kind } : null;
}
