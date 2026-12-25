import { crc32, deflateSync } from "node:zlib";

const chunk = (name, data) => {
  const body = Buffer.concat([Buffer.from(name), data]), size = Buffer.alloc(4), sum = Buffer.alloc(4);
  size.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([size, body, sum]);
};
const paeth = (a, b, c) => {
  const p = a + b - c, [pa, pb, pc] = [a, b, c].map(n => Math.abs(p - n));
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
};

export function png({ columns, rows, bytes }) {
  const solid = !bytes.some((n, i) => i % 4 === 3 && n < 255), step = solid ? 3 : 4, line = columns * step, pixels = new Uint8Array(line * rows);
  for (let i = 0, at = 0; i < bytes.length; i += 4, at += step) {
    pixels[at] = bytes[i + 2];
    pixels[at + 1] = bytes[i + 1];
    pixels[at + 2] = bytes[i];
    if (!solid) pixels[at + 3] = bytes[i + 3];
  }
  const out = Buffer.alloc((line + 1) * rows);
  for (let y = 0; y < rows; y++) {
    const tries = [0, 1, 2, 4].map(kind => {
      const row = Buffer.alloc(line + 1);
      row[0] = kind;
      for (let x = 0; x < line; x++) {
        const at = y * line + x, left = x >= step ? pixels[at - step] : 0, up = y ? pixels[at - line] : 0;
        row[x + 1] = pixels[at] - (kind === 1 ? left : kind === 2 ? up : kind === 4 ? paeth(left, up, x >= step && y ? pixels[at - line - step] : 0) : 0);
      }
      return { row, cost: row.reduce((sum, n) => sum + (n < 128 ? n : 256 - n), 0) };
    });
    tries.reduce((best, one) => one.cost < best.cost ? one : best).row.copy(out, y * (line + 1));
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(columns);
  head.writeUInt32BE(rows, 4);
  head.set([8, solid ? 2 : 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(out, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}
