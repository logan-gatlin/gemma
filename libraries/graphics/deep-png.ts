import { inflateSync } from "node:zlib";
import { toLight } from "./color-profile.ts";

export type Room = (width: number, height: number) => void;
const damaged = "This picture is damaged", { ceil, abs } = Math;
const passes = [[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]];

function undo(rows: Uint8Array, at: number, long: number, step: number, filter: number, above: number) {
  const left = (i: number) => i < step ? 0 : rows[at + i - step], up = (i: number) => above < 0 ? 0 : rows[above + i];
  if (filter === 1) for (let i = step; i < long; i++) rows[at + i] += rows[at + i - step];
  else if (filter === 2) {
    if (above >= 0) for (let i = 0; i < long; i++) rows[at + i] += rows[above + i];
  } else if (filter === 3) for (let i = 0; i < long; i++) rows[at + i] += left(i) + up(i) >> 1;
  else if (filter === 4) for (let i = 0; i < long; i++) {
    const a = left(i), b = up(i), c = i < step || above < 0 ? 0 : rows[above + i - step], p = b - c, q = a - c, x = abs(p), y = abs(q), z = abs(p + q);
    rows[at + i] += x <= y && x <= z ? a : y <= z ? b : c;
  } else if (filter) throw damaged;
}

export const isDeep = (bytes: Buffer) => bytes.length > 32 && bytes.readUInt32BE(0) === 0x89504e47 && bytes[24] === 16;

export function readDeepPng(bytes: Buffer, roomFor: Room) {
  const width = bytes.readUInt32BE(16), height = bytes.readUInt32BE(20), kind = bytes[25], channels = [1, 0, 3, 0, 2, 0, 4][kind], step = 2 * channels, parts: Buffer[] = [];
  if (!channels) throw damaged;
  roomFor(width, height);
  let profile: Buffer | undefined, clear: Buffer | undefined;
  for (let at = 8; at + 8 < bytes.length;) {
    const size = bytes.readUInt32BE(at), name = bytes.toString("latin1", at + 4, at + 8), body = bytes.subarray(at + 8, at + 8 + size);
    if (name === "IDAT") parts.push(body);
    if (name === "iCCP") profile = inflateSync(body.subarray(body.indexOf(0) + 2));
    if (name === "tRNS") clear = body;
    at += size + 12;
  }
  const rows = inflateSync(Buffer.concat(parts)), words = new Uint16Array(4 * width * height), values = new Float16Array(words.buffer);
  const { curves, matrix } = toLight(profile), [red, green, blue] = curves.map(curve => Float16Array.from(curve)).map(curve => new Uint16Array(curve.buffer));
  const alphas = new Uint16Array(Float16Array.from({ length: 65536 }, (_, i) => i / 65535).buffer);
  const colored = channels > 2, part = channels % 2 ? 0 : step - 2, g = colored ? 2 : 0, b = colored ? 4 : 0;
  let at = 0;
  for (const [x0, y0, dx, dy] of bytes[28] ? passes : [[0, 0, 1, 1]]) {
    const across = ceil((width - x0) / dx), down = across > 0 ? ceil((height - y0) / dy) : 0, long = across * step;
    for (let y = 0; y < down; y++) {
      const filter = rows[at++];
      if (at + long > rows.length) throw damaged;
      undo(rows, at, long, step, filter, y ? at - long - 1 : -1);
      for (let from = at, to = 4 * ((y0 + y * dy) * width + x0); from < at + long; from += step, to += 4 * dx) {
        const [i, j, k] = [rows[from] << 8 | rows[from + 1], rows[from + g] << 8 | rows[from + g + 1], rows[from + b] << 8 | rows[from + b + 1]];
        const alpha = part ? rows[from + part] << 8 | rows[from + part + 1] : clear && rows.compare(clear, 0, channels * 2, from, from + channels * 2) === 0 ? 0 : 65535;
        words[to + 3] = alphas[alpha];
        if (!alpha) continue;
        if (matrix) {
          const x = curves[0][i], y = curves[1][j], z = curves[2][k];
          for (let n = 0; n < 3; n++) values[to + n] = matrix[n][0] * x + matrix[n][1] * y + matrix[n][2] * z;
        } else words[to] = red[i], words[to + 1] = green[j], words[to + 2] = blue[k];
        if (alpha < 65535) for (let n = 0; n < 3; n++) values[to + n] *= alpha / 65535;
      }
      at += long;
    }
  }
  return { width, height, data: words };
}
