import { readFileSync, readdirSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { folder, make } from "./onnx-files.js";

export const print = (data, width) => [0n, 1n].map(seed => Bun.hash.xxHash3(data, seed + BigInt(width)).toString(16).padStart(16, "0")).join("");

const most = { files: 200, bytes: 200e6 };

export function recall(name, length, path = folder("results")) {
  const file = join(path, name);
  try {
    const data = Bun.zstdDecompressSync(readFileSync(file));
    if (data.length !== length) return null;
    const now = new Date();
    utimesSync(file, now, now);
    return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  } catch {
    return null;
  }
}

export function remember(name, data, path = folder("results")) {
  try {
    const file = join(make(path), name), part = `${file}.${process.pid}`;
    writeFileSync(part, Bun.zstdCompressSync(data), { mode: 0o600 });
    renameSync(part, file);
    const files = readdirSync(path).map(name => ({ file: join(path, name), ...statSync(join(path, name), { throwIfNoEntry: false }) }));
    let bytes = 0;
    files.sort((a, b) => b.mtimeMs - a.mtimeMs).forEach(({ file, size = 0 }, i) => {
      bytes += size;
      if (i >= most.files || bytes > most.bytes && i) rmSync(file, { force: true });
    });
  } catch (error) {
    console.error(error);
  }
}
