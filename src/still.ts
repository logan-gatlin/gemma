const waiting: (() => void)[] = [];
let active = 0;

async function pixels(stream: ReadableStream<Uint8Array>) {
  const header = new Uint8Array(12), tail = new Uint8Array(4);
  let offset = 0, width = 0, height = 0, step = 0, bytes: Uint8Array<SharedArrayBuffer> | undefined;
  const incomplete = "This picture is incomplete.";
  for await (let chunk of stream) {
    if (!bytes) {
      const piece = chunk.subarray(0, 12 - offset);
      header.set(piece, offset);
      offset += piece.length;
      if (offset < 12) continue;
      const view = new DataView(header.buffer);
      width = view.getUint32(0, true);
      height = view.getUint32(4, true);
      step = view.getUint32(8, true);
      if (!width || !height || width * height > 100_000_000 || step !== 4 && step !== 8) throw Error(incomplete);
      bytes = new Uint8Array(new SharedArrayBuffer(width * height * step));
      chunk = chunk.subarray(piece.length);
      offset = 0;
    }
    if (offset < bytes.length) {
      const piece = chunk.subarray(0, bytes.length - offset);
      bytes.set(piece, offset);
      chunk = chunk.subarray(piece.length);
      offset += piece.length;
    }
    if (chunk.length) {
      if (step !== 8 || offset + chunk.length > bytes.length + tail.length) throw Error(incomplete);
      tail.set(chunk, offset - bytes.length);
      offset += chunk.length;
    }
  }
  if (!bytes || offset !== bytes.length + (step === 8 ? 4 : 0)) return;
  if (step === 4) return { width, height, data: bytes };
  const brightest = new DataView(tail.buffer).getFloat32(0, true);
  return { width, height, data: new Float16Array(bytes.buffer), brightest, clipped: brightest > 65504 };
}

export async function readPicture(program: string, path: string, signal?: AbortSignal) {
  signal?.throwIfAborted();
  if (active < 2) active++;
  else await new Promise<void>(ready => waiting.push(ready));
  try {
    signal?.throwIfAborted();
    const reader = Bun.spawn([program, "image", path], { stdin: "ignore", stdout: "pipe", stderr: "pipe", windowsHide: true, signal, env: { ...process.env, RAYON_NUM_THREADS: "4" } });
    try {
      const [code, picture, error] = await Promise.all([reader.exited, pixels(reader.stdout), new Response(reader.stderr).text()]);
      signal?.throwIfAborted();
      if (code || !picture) throw Error(error.trim().split("\n").at(-1) || "This picture is too large or damaged.");
      return { ...picture, cameraJpeg: error.includes("Camera JPEG") };
    } finally {
      if (reader.exitCode === null) reader.kill();
      await reader.exited;
    }
  } finally {
    const next = waiting.shift();
    if (next) next();
    else active--;
  }
}
