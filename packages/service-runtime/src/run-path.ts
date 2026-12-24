export function runComponent(id: string, windows = process.platform === 'win32'): string {
  if (!windows) return id;
  let name = 'run-v1-';
  for (const byte of Buffer.from(id)) {
    const char = String.fromCharCode(byte);
    name += /^[a-z0-9_-]$/.test(char) ? char : '~' + byte.toString(16).padStart(2, '0');
  }
  return name;
}
