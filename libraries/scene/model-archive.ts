import { zipSync, type Zippable } from "fflate";
import { archive } from "./packed-files.ts";

export function unzip(bytes: Uint8Array) {
  const { names, get } = archive(Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength), 4096);
  const files: Record<string, Uint8Array> = Object.create(null);
  let budget = 256 * 1024 * 1024;
  for (const name of names) {
    const data = get(name, budget);
    budget -= data.length;
    files[name] = data;
  }
  return files;
}

export function aligned(files: Record<string, Uint8Array>) {
  const entries: Zippable = {};
  let offset = 0;
  for (const [name, bytes] of Object.entries(files)) {
    const start = offset + 30 + Buffer.byteLength(name) + 4;
    const pad = (64 - start % 64) % 64;
    entries[name] = [bytes, { extra: { 0x1986: new Uint8Array(pad) } }];
    offset = start + pad + bytes.length;
  }
  return zipSync(entries, { level: 0 });
}
