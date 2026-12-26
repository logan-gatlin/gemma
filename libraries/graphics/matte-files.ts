import { readFileSync, readdirSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { folder, make } from "./onnx-files.ts";

export const print = (data: Uint8Array, width: number) => [0n, 1n].map(seed => Bun.hash.xxHash3(data, seed + BigInt(width)).toString(16).padStart(16, "0")).join("");

const most = { files: 200, bytes: 200e6 };

export function recall(name: string, length: number, path = folder("results")) {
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

export function remember(name: string, data: Uint8Array, path = folder("results")) {
  try {
    const file = join(make(path), name), part = `${file}.${process.pid}`;
    writeFileSync(part, Bun.zstdCompressSync(data), { mode: 0o600 });
    renameSync(part, file);
    const files = readdirSync(path).map(name => {
      const file = join(path, name), found = statSync(file, { throwIfNoEntry: false });
      return { file, size: found?.size ?? 0, time: found?.mtimeMs ?? 0 };
    });
    let bytes = 0;
    files.sort((a, b) => b.time - a.time).forEach(({ file, size }, i) => {
      bytes += size;
      if (i >= most.files || bytes > most.bytes && i) rmSync(file, { force: true });
    });
  } catch (error) {
    console.error(error);
  }
}
