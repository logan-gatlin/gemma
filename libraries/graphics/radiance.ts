import type { Table } from "@gemma/core";
import type { Room } from "./deep-png.ts";

const bits = new Uint16Array(65536), values = new Float16Array(bits.buffer);
for (let i = 256; i < 65536; i++) values[i] = Math.min(65504, (i & 255) * 2 ** ((i >> 8) - 136));
const one = 0x3c00, damaged = "This picture is damaged";

function headerOf(bytes: Buffer) {
  const lines: string[] = [];
  for (let at = 0; ;) {
    const end = bytes.indexOf(10, at);
    if (end < 0 || end > 65536) throw damaged;
    lines.push(bytes.toString("latin1", at, end).trim());
    at = end + 1;
    if (lines.at(-2) === "" && lines.length > 2) return { lines, at };
  }
}

function scan(bytes: Uint8Array, at: number, line: Uint8Array, width: number): number {
  if (width > 7 && width < 32768 && bytes[at] === 2 && bytes[at + 1] === 2 && bytes[at + 2] < 128) {
    if ((bytes[at + 2] << 8 | bytes[at + 3]) !== width) throw damaged;
    at += 4;
    for (let k = 0; k < 4; k++) for (let i = k; i < 4 * width;) {
      const count = bytes[at++], end = i + 4 * (count > 128 ? count - 128 : count);
      if (!count || end > 4 * width + k) throw damaged;
      if (count > 128) {
        for (const byte = bytes[at++]; i < end; i += 4) line[i] = byte;
      } else for (; i < end; i += 4) line[i] = bytes[at++];
    }
    return at;
  }
  for (let i = 0, shift = 0; i < 4 * width; at += 4) {
    if (at + 4 > bytes.length) throw damaged;
    if (i && bytes[at] === 1 && bytes[at + 1] === 1 && bytes[at + 2] === 1) {
      for (let count = bytes[at + 3] << shift; count > 0 && i < 4 * width; count--, i += 4) line.copyWithin(i, i - 4, i);
      shift += 8;
    } else {
      line.set(bytes.subarray(at, at + 4), i);
      i += 4, shift = 0;
    }
  }
  return at;
}

export function readRadiance(bytes: Buffer, roomFor: Room) {
  let { lines, at } = headerOf(bytes);
  if (lines.some(line => /^FORMAT=.*xyze/.test(line))) throw "This HDR picture has XYZ colors, and Gemma reads only RGB";
  const [, first, tall, second, wide] = /^([+-][XY]) (\d+) ([+-][XY]) (\d+)$/.exec(lines[lines.length - 1]) ?? [], turned = first?.[1] === "X";
  if (!first || first[1] === second[1]) throw damaged;
  const count = +tall, length = +wide, [width, height] = turned ? [count, length] : [length, count];
  roomFor(width, height);
  const data = new Uint16Array(4 * width * height), line = new Uint8Array(4 * length);
  const strides: Table<number> = { X: 4, Y: 4 * width }, ends: Table<number> = { X: width - 1, Y: height - 1 };
  const way = ([sign, axis]: string) => sign === (axis === "X" ? "+" : "-") ? [0, strides[axis]] : [ends[axis] * strides[axis], -strides[axis]];
  const [down, up] = [way(first), way(second)];
  let clipped = false;
  for (let y = 0; y < count; y++) {
    at = scan(bytes, at, line, length);
    if (at > bytes.length) throw damaged;
    for (let i = 0, to = down[0] + y * down[1] + up[0]; i < line.length; i += 4, to += up[1]) {
      const power = line[i + 3] << 8;
      data[to] = bits[power | line[i]];
      data[to + 1] = bits[power | line[i + 1]];
      data[to + 2] = bits[power | line[i + 2]];
      data[to + 3] = one;
      if (data[to] === 0x7bff || data[to + 1] === 0x7bff || data[to + 2] === 0x7bff) clipped = true;
    }
  }
  return { width, height, data, clipped };
}
