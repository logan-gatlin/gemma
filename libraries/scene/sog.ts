import { realpath } from "node:fs/promises";
import { dirname, join } from "node:path";
import { archive, png } from "./packed-files.ts";
import { decodeImage, openFile } from "@gemma/graphics/image-file.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { damaged } from "./ply.ts";
import { kept, roomFor } from "./scan.ts";
import { dc, type Splats } from "./splat-file.ts";
import type { Points } from "./write-cloud.ts";

const { abs, ceil, cos, exp, expm1, hypot, log, log1p, max, min, PI, round, sign, sin, sqrt, SQRT2 } = Math;
interface Layer { files: string[]; mins: number[]; maxs: number[]; codebook: number[] }
interface Meta { version?: number; count: number; means: Layer & { shape: number[] }; scales: Layer; quats: Layer; sh0: Layer }

export async function sog(file: string, bytes: Buffer): Promise<Splats> {
  const get = bytes[0] === 80 ? archive(bytes, 128).get : null, files: string[] = [];
  if (!get && bytes.length > 1048576) throw "The SOG metadata is too large";
  const meta: Meta = JSON.parse((get ? get("meta.json", 1048576) : bytes).toString());
  if (!meta || !meta.means || !meta.quats || !meta.scales || !meta.sh0) throw "This is not a SOG scene";
  const { means, scales, quats, sh0, version } = meta;
  if (version !== undefined && ![1, 2, 3].includes(version)) throw "Use a SOG file in version 1, 2 or 3";
  const old = !version || version === 1, total = old ? means.shape?.[0] : meta.count;
  if (!Number.isSafeInteger(total) || total <= 0) throw damaged;
  const limit = max(65536, ceil(total * 1.25));
  roomFor(bytes.length + 44 * limit + kept(total) * 112);
  async function load(name: string) {
    if (typeof name !== "string" || !/^[^/\\:\0]+\.webp$/i.test(name)) throw "Keep the WebP files beside the SOG metadata";
    const path = join(dirname(file), name);
    if (!get) {
      if (dirname(await realpath(path)) !== await realpath(dirname(file))) throw "Keep the WebP files beside the SOG metadata";
      files.push(path);
    }
    const size = limit * 5;
    const data = get ? get(name, size) : await (await openFile(path, undefined, n => { if (n > size) throw damaged; })).slice();
    if (data.toString("ascii", 8, 12) !== "WEBP") throw damaged;
    const { width, height } = await new Bun.Image(data, { maxPixels: limit }).metadata();
    if (width * height < total || width * height > limit) throw damaged;
    return (await decodeImage(data)).data;
  }
  for (const layer of [means, scales, quats, sh0]) if (!Array.isArray(layer.files)) throw "A SOG layer has no image files";
  const lo = await load(means.files[0]), hi = await load(means.files[1]), sizes = await load(scales.files[0]), colors = await load(sh0.files[0]), q = await load(quats.files[0]);
  const value = (layer: Layer, k: number, n: number) => layer.mins[k] + (layer.maxs[k] - layer.mins[k]) * n;
  return { total, files, decode(row, i) {
    const at = 4 * i;
    for (let k = 0; k < 3; k++) {
      const p = value(means, k, (lo[at + k] + hi[at + k] * 256) / 65535), c = colors[at + k], s = sizes[at + k];
      row[k] = sign(p) * expm1(abs(p));
      row[3 + k] = 0.5 + dc * (old ? value(sh0, k, c / 255) : sh0.codebook[c]);
      row[7 + k] = exp(old ? value(scales, k, s / 255) : scales.codebook[s]);
    }
    const a = colors[at + 3];
    row[6] = old ? 1 / (1 + exp(-value(sh0, 3, a / 255))) : version === 3 ? min(1, (a / 204) ** 2) : a / 255;
    if (version === 3) {
      const x = q[at] - 128, y = q[at + 1] - 128, z = q[at + 2] - 128;
      const r = hypot(x, y, z), angle = r * PI / 254, factor = r ? sin(angle) / r : 0;
      row[10] = cos(angle);
      row[11] = x * factor;
      row[12] = y * factor;
      row[13] = z * factor;
    } else {
      const largest = q[at + 3] - 252;
      if (largest < 0) throw damaged;
      let square = 1;
      for (let k = 0, n = 0; k < 4; k++) if (k !== largest) {
        const part = (q[at + n++] / 127.5 - 1) / SQRT2;
        row[10 + k] = part;
        square -= part * part;
      }
      row[10 + largest] = sqrt(max(0, square));
    }
  } };
}

async function webp(width: number, height: number, pixels: Uint8Array) {
  return new Bun.Image(png({ width, height, data: pixels }, 0)).webp({ lossless: true }).bytes();
}

const signed = (n: number) => sign(n) * log1p(abs(n));
function palette(low: number, high: number, name: string) {
  const codebook = Array.from({ length: 256 }, (_, i) => low + (high - low) * (i / 255));
  return { codebook, files: [name + ".webp"], index: (n: number) => round(255 * (n - low) / (high - low || 1)) };
}

export function writeSog({ count, low, high, xyz, alpha, channel, radius, each }: Points) {
  const width = ceil(sqrt(count) / 4) * 4, height = ceil(count / width / 4) * 4;
  const layer = () => new Uint8Array(width * height * 4).fill(255);
  const lo = layer(), hi = layer(), colors = layer(), sizes = layer(), turn = layer();
  const means = { mins: three(k => signed(k ? -high[k] : low[k])), maxs: three(k => signed(k ? -low[k] : high[k])), files: ["means_l.webp", "means_u.webp"] };
  let r0 = Infinity, r1 = -Infinity, c0 = Infinity, c1 = -Infinity;
  each(i => {
    for (let k = 0; k < 3; k++) {
      const r = radius(i, k), c = channel(i, k);
      if (!(r >= 0 && r < 1e30)) throw "Every splat needs three valid radii";
      r0 = min(r0, r);
      r1 = max(r1, r);
      c0 = min(c0, c);
      c1 = max(c1, c);
    }
  });
  const scales = palette(log(max(1e-30, r0)), log(max(1e-30, r1)), "scales"), sh0 = palette((c0 - 0.5) / dc, (c1 - 0.5) / dc, "sh0");
  const meta = { version: 2, count, means, quats: { files: ["quats.webp"] }, scales, sh0 };
  return {
    set(i: number, j: number, q: Float64Array) {
      const at = 4 * j;
      for (let k = 0; k < 3; k++) {
        const p = signed(xyz(i, k) * (k ? -1 : 1)), n = round(65535 * (p - means.mins[k]) / (means.maxs[k] - means.mins[k] || 1));
        lo[at + k] = n & 255;
        hi[at + k] = n >> 8;
        colors[at + k] = sh0.index((channel(i, k) - 0.5) / dc);
        sizes[at + k] = scales.index(log(max(1e-30, radius(i, k))));
      }
      colors[at + 3] = round(255 * alpha(i));
      let largest = 0;
      for (let k = 1; k < 4; k++) if (abs(q[k]) > abs(q[largest])) largest = k;
      for (let k = 0, n = 0; k < 4; k++) if (k !== largest) turn[at + n++] = round(127.5 * (1 + sign(q[largest]) * q[k] * SQRT2));
      turn[at + 3] = 252 + largest;
    },
    async finish() {
      const files: Record<string, string | Uint8Array> = { "meta.json": JSON.stringify(meta) };
      for (const [name, pixels] of Object.entries({ means_l: lo, means_u: hi, quats: turn, scales: sizes, sh0: colors })) files[name + ".webp"] = await webp(width, height, pixels);
      return new Bun.Archive(files, { format: "zip", compress: "store" }).bytes();
    },
  };
}
