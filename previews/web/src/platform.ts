export const supportsAppleContainer = process.platform === 'darwin';
export const requiresListenerIdentity = process.platform === 'win32';
export const writerLock = process.platform === 'win32' ? 'bundle-writer-lock.exe' : 'bundle-writer-lock';
