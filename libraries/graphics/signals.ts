let count = 0;
const signal = () => count++;
export const DONE = signal(), LOST = signal(), KIND = signal(), HELD = signal(), WAITS = signal(), ROOM = signal(), SIDE = signal(), OWN = signal(), SHARED = signal(), BUILDS = signal(), LONGEST = signal(), BUFFERS = signal();

export const signalled = () => new Int32Array(new SharedArrayBuffer(4 * count));
