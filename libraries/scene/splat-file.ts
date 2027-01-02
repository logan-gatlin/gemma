import { gunzipSync, zstdDecompressSync } from "node:zlib";
import { damaged, viewOf } from "./ply.ts";
import { kept, roomFor } from "./scan.ts";

export interface Splats { total: number; files?: readonly string[]; decode(row: Float64Array, index: number): void }
const { exp, max, sqrt, SQRT2 } = Math;
export const dc = 1 / sqrt(4 * Math.PI);

export function spz(bytes: Buffer): Splats {
  const gzip = bytes[0] === 31, source = gzip ? gunzipSync(bytes, { maxOutputLength: 384 << 20 }) : bytes;
  if (source.toString("ascii", 0, 4) !== "NGSP") throw "This is not a compressed SPZ file";
  const version = source.readUInt32LE(4), total = source.readUInt32LE(8), degree = source[12], bits = source[13];
  if (![2, 3, 4].includes(version)) throw "Use SPZ version 2, 3 or 4";
  if (!total || degree > 4 || bits > 24) throw damaged;
  const sizes = [9, 1, 3, 3, version === 2 ? 3 : 4, 3 * degree * (degree + 2)].map(n => n * total);
  roomFor(bytes.length + (gzip ? source.length : 0) + kept(total) * 112 + (version === 4 ? total * 20 : 0));
  let start = 16;
  const streams: Buffer[] = [];
  if (version === 4) {
    const toc = source.readUInt32LE(16), count = source[15];
    if (toc < 32 || count !== (degree ? 6 : 5)) throw damaged;
    start = toc + count * 16;
    for (let i = 0; i < count; i++) {
      const at = toc + 16 * i, length = Number(source.readBigUInt64LE(at)), size = Number(source.readBigUInt64LE(at + 8));
      if (size !== sizes[i] || start + length > source.length) throw damaged;
      if (i < 5) {
        const data = zstdDecompressSync(source.subarray(start, start + length), { maxOutputLength: size });
        if (data.length !== size) throw damaged;
        streams.push(data);
      }
      start += length;
    }
  } else for (const size of sizes) {
    if (start + size > source.length) throw damaged;
    streams.push(source.subarray(start, start + size));
    start += size;
  }
  const [xyz, alpha, rgb, scale, rotation] = streams, unit = 2 ** -bits;
  return { total, decode(row, i) {
    row[6] = alpha[i] / 255;
    for (let k = 0; k < 3; k++) {
      const at = i * 3 + k;
      row[k] = xyz.readIntLE(3 * at, 3) * unit * (k ? -1 : 1);
      row[3 + k] = 0.5 + (rgb[at] / 255 - 0.5) * dc / 0.15;
      row[7 + k] = exp(scale[at] / 16 - 10);
    }
    let square = 1;
    if (version === 2) {
      for (let k = 0; k < 3; k++) {
        const part = rotation[3 * i + k] / 127.5 - 1;
        row[11 + k] = part;
        square -= part * part;
      }
      row[10] = sqrt(max(0, square));
    } else {
      let q = rotation.readUInt32LE(i * 4);
      const largest = q >>> 30;
      for (let k = 3; k >= 0; k--) if (k !== largest) {
        const part = (q & 511) * (q & 512 ? -1 : 1) / (511 * SQRT2);
        row[k === 3 ? 10 : 11 + k] = part;
        square -= part * part;
        q >>>= 10;
      }
      row[largest === 3 ? 10 : 11 + largest] = sqrt(max(0, square));
    }
    row[12] *= -1;
    row[13] *= -1;
  } };
}

export function ksplat(bytes: Buffer): Splats {
  const sections = bytes.readUInt32LE(4), total = bytes.readUInt32LE(16), level = bytes.readUInt16LE(20);
  let base = 4096 + sections * 1024;
  if (total * (level ? 24 : 44) > bytes.length - base) throw "This KSPLAT file ends before all its points";
  if (level > 2 || !total || !sections || base > bytes.length || sections > 65536) throw damaged;
  roomFor(bytes.length + kept(total) * 112);
  const view = viewOf(bytes), width = level ? 2 : 4;
  const number = (at: number) => level ? view.getFloat16(at, true) : view.getFloat32(at, true);
  let n = 0, end = 0, stride = 0, bucket = 0, bucketEnd = 0, full = 0, count = 0, size = 0, origin = 0, factor = 0, range = 0, data = 0, meta = 0;
  return { total, decode(row, i) {
    while (i >= end) {
      if (n >= sections) throw damaged;
      const at = 4096 + 1024 * n++, capacity = bytes.readUInt32LE(at + 4), used = bytes.readUInt32LE(at) || capacity;
      size = bytes.readUInt32LE(at + 8);
      count = bytes.readUInt32LE(at + 12);
      full = bytes.readUInt32LE(at + 32);
      const partial = bytes.readUInt32LE(at + 36), degree = bytes.readUInt16LE(at + 40);
      if (used > capacity || degree > 3 || level && (full + partial !== count || bytes.readUInt16LE(at + 20) !== 12)) throw damaged;
      range = bytes.readUInt32LE(at + 24) || 32767;
      factor = bytes.readFloatLE(at + 16) / (2 * range);
      stride = 10 * width + 4 + degree * (degree + 2) * 3 * (4 >> level);
      meta = base;
      origin = meta + 4 * partial;
      data = origin + count * 12;
      base = data + stride * capacity;
      if (base > bytes.length) throw damaged;
      bucket = -1;
      bucketEnd = end;
      data -= stride * end;
      end += used;
    }
    if (level) while (i >= bucketEnd) {
      if (++bucket >= count) throw damaged;
      bucketEnd += bucket < full ? size : bytes.readUInt32LE(meta + 4 * (bucket - full));
    }
    const at = data + stride * i;
    for (let k = 0; k < 3; k++) {
      row[k] = level ? bytes.readFloatLE(origin + bucket * 12 + k * 4) + factor * (bytes.readUInt16LE(at + k * 2) - range) : number(at + k * 4);
      row[7 + k] = number(at + (3 + k) * width);
    }
    for (let k = 0; k < 4; k++) {
      row[3 + k] = bytes[at + width * 10 + k] / 255;
      row[10 + k] = number(at + (6 + k) * width);
    }
  } };
}
