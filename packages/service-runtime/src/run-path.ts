export function runComponent(id: string, windows = process.platform === 'win32'): string {
  if (!windows) return id;
  let name = 'run-v1-';
  for (const byte of Buffer.from(id)) {
    const char = String.fromCharCode(byte);
    name += /^[a-z0-9_-]$/.test(char) ? char : '~' + byte.toString(16).padStart(2, '0');
  }
  return name;
}

// Match native_filesystem::run_identity. Never treat an encoded path as a logical ID.
export function runIdentity(name: string, windows = process.platform === 'win32'): string | null {
  let id = name;
  if (windows) {
    if (!/^run-v1-(?:[a-z0-9_-]|~[a-f0-9]{2})+$/.test(name)) return null;
    try {
      id = decodeURIComponent(name.slice('run-v1-'.length).replaceAll('~', '%'));
    } catch {
      return null;
    }
  }
  const split = id.lastIndexOf('::');
  if (split <= 0 || split + 2 === id.length || /[\\/\0]/.test(id)) return null;
  return runComponent(id, windows) === name ? id : null;
}
