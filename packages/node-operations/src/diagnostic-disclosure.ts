export function sensitiveDiagnosticKey(key: string): boolean {
  return /^(authorization|apikey|accesstoken|refreshtoken|token|password|cookie|setcookie|privatekey|clientsecret|prompt|systemprompt|userprompt|messages|content|body|arguments|toolarguments|input|output|requestbody|env|environment|fullparams)$/.test(key.toLowerCase().replace(/[-_]/g, ''));
}
function structured(value: unknown, depth: number): unknown {
  if (depth > 8) return '[Further diagnostic data omitted]';
  if (Array.isArray(value)) return value.map(item => structured(item, depth + 1));
  if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key,item]) =>
    [key, sensitiveDiagnosticKey(key) ? '[redacted by Sdable]' : structured(item, depth + 1)]));
  return typeof value === 'string' ? plainText(value) : value;
}
function plainText(value: string): string {
  return value
    .replace(/((?:authorization|cookie)["']?\s*[:=]\s*)[^\r\n]+/gi, '$1[redacted]')
    .replace(/((?:api[_-]?key|access[_-]?token|refresh[_-]?token|token|password|client[_-]?secret|private[_-]?key)["']?\s*[:=]\s*)(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[^\s,;]+)/gi, '$1[redacted]')
    .replace(/\bbearer\s+[^\s,;]+/gi, 'bearer [redacted]');
}
export function diagnosticText(value: string): string {
  try {
    let parsed: unknown = JSON.parse(value);
    if (typeof parsed === 'string' && parsed !== value) {
      const encoded = parsed;
      try { parsed = JSON.parse(encoded); } catch { return plainText(encoded); }
    }
    const safe = JSON.stringify(structured(parsed, 0));
    return safe === JSON.stringify(parsed) ? plainText(value) : safe;
  } catch { return plainText(value); }
}
