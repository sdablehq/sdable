import { connect } from 'node:net';

// A one-way liveness marker. The Host must independently verify the listener
// and its sole input window before and after this read.
export function readWindowsStatus(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = connect(port, '127.0.0.1');
    let value = '';
    const deadline = setTimeout(() => done(false), 1000);
    function done(ready: boolean) {
      clearTimeout(deadline);
      socket.destroy();
      resolve(ready);
    }
    socket.on('error', () => done(false));
    socket.on('data', (chunk) => {
      value += chunk.toString('latin1');
      if (value.length > 64) done(false);
    });
    socket.on('end', () => done(value === 'SDABLE_PREVIEW_READY_V1\n'));
    socket.on('close', () => done(false));
  });
}
