import { crc32, deflateSync, inflateRawSync } from "node:zlib";
import type { Pixels } from "./model-plain.ts";

const damaged = "This archive is damaged";

export function archive(bytes: Buffer, limit: number) {
  const end = bytes.lastIndexOf("PK\x05\x06"), entries = new Map<string, number>();
  if (end < 0 || end + 22 > bytes.length || end < bytes.length - 65557) throw damaged;
  const count = bytes.readUInt16LE(end + 10);
  if (count > limit) throw "This archive has too many files";
  let at = bytes.readUInt32LE(end + 16);
  for (let i = 0; i < count; i++) {
    if (bytes.readUInt32LE(at) !== 0x02014b50) throw damaged;
    const length = bytes.readUInt16LE(at + 28);
    const name = bytes.toString("utf8", at + 46, at + 46 + length);
    if (!name || /[\\:\0]|^\//.test(name) || name.split("/").some(word => word === ".." || word === "__proto__")) throw "This archive has an unsafe file name";
    if (entries.has(name)) throw "Two files in this archive have the same name";
    if (!name.endsWith("/")) entries.set(name, at);
    at += 46 + length + bytes.readUInt16LE(at + 30) + bytes.readUInt16LE(at + 32);
  }
  function get(name: string, limit: number) {
    const at = entries.get(name);
    if (at === undefined) throw "The archive is missing " + name;
    const local = bytes.readUInt32LE(at + 42), length = bytes.readUInt32LE(at + 20), size = bytes.readUInt32LE(at + 24), method = bytes.readUInt16LE(at + 10);
    if (bytes.readUInt32LE(local) !== 0x04034b50 || bytes.readUInt16LE(at + 8) & 1) throw damaged;
    const start = local + 30 + bytes.readUInt16LE(local + 26) + bytes.readUInt16LE(local + 28);
    if (size > limit) throw "The unpacked archive is too large";
    if (start + length > end || method !== 0 && method !== 8) throw damaged;
    const data = bytes.subarray(start, start + length);
    const result = method === 8 ? inflateRawSync(data, { maxOutputLength: size || 1 }) : data;
    if (result.length !== size || crc32(result) !== bytes.readUInt32LE(at + 16)) throw damaged;
    return result;
  }
  return { names: entries.keys(), get };
}

export function png({ width, height, data }: Pixels, level = 3) {
  function chunk(name: string, bytes: Uint8Array) {
    const block = Buffer.alloc(bytes.length + 12);
    block.writeUInt32BE(bytes.length);
    block.write(name, 4);
    block.set(bytes, 8);
    block.writeUInt32BE(crc32(block.subarray(4, -4)), block.length - 4);
    return block;
  }
  const head = Buffer.alloc(13), stride = 4 * width, rows = Buffer.alloc((stride + 1) * height);
  head.writeUInt32BE(width);
  head.writeUInt32BE(height, 4);
  head.set([8, 6], 8);
  for (let y = 0; y < height; y++) rows.set(data.subarray(y * stride, (y + 1) * stride), y * (stride + 1) + 1);
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", head), chunk("IDAT", deflateSync(rows, { level })), chunk("IEND", Buffer.alloc(0))]);
}
