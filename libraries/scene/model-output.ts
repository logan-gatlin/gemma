import type { Transform, Vector2, Vector4 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
export { png } from "./packed-files.ts";
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { basename, dirname, extname, join } from "node:path";
import type { Pixels } from "./model-plain.ts";

interface Look {
  readonly tint: Vector4; readonly alpha: string; readonly repeat?: Vector2;
  readonly image?: Pixels; readonly normalMap?: Pixels; readonly metal: number | Pixels; readonly roughness: number | Pixels;
}
export interface Part {
  readonly position: Float32Array; readonly normal?: Float32Array; readonly uv?: Float32Array; readonly color?: Float32Array;
  readonly name: string; readonly material: Look; readonly placement: Transform<3>; readonly instances?: { readonly rows: Float64Array; readonly row: number };
}
export interface Snapshot { readonly parts: readonly Part[]; readonly warnings: Set<string> }
export type Beside = (ending: string, bytes: Uint8Array | string) => string;
export const byte = (n: number) => Math.round(255 * clamp(n));
export const linearSize = (parts: readonly Part[]) => parts.reduce((size, part) => size + part.position.length / 3, 0);
export const painted = ({ color, material: { tint } }: Part) => !!color || tint.some(n => n !== 1);
export const textured = ({ material: m }: Part) => !!m.image || !!m.normalMap || typeof m.metal !== "number" || typeof m.roughness !== "number";
export const clean = (name: string) => name.replace(/[\\#\r\n\0]/g, "_");
export const verticesOf = ({ position }: Part) => position.length / 3;

export function neighborsOf(path: string) {
  const stem = basename(path, extname(path)).replace(/[^a-zA-Z0-9_-]/g, "_").slice(0, 60);
  const files = new Map<string, Buffer>();
  const beside: Beside = (ending, data) => {
    const bytes = Buffer.from(data), hash = createHash("sha256").update(bytes).digest("hex").slice(0, 16);
    const name = stem + "-" + hash + "." + ending;
    files.set(name, bytes);
    return name;
  };
  async function publish() {
    for (const [name, bytes] of files) {
      const file = join(dirname(path), name);
      try { await writeFile(file, bytes, { flag: "wx" }); }
      catch (error) {
        if ((error as NodeJS.ErrnoException).code !== "EEXIST" || !bytes.equals(await readFile(file))) throw error;
      }
    }
  }
  return { beside, publish };
}

export function coordinates({ uv, material: { repeat = [1, 1] } }: Part) {
  return uv?.map((value, i) => value * repeat[i % 2]);
}

export function colors(part: Part, tint = true) {
  const { color, material } = part, count = verticesOf(part), width = color ? color.length / count : 0;
  return Float32Array.from({ length: 4 * count }, (_, i) => {
    const k = i % 4;
    return clamp((tint ? material.tint[k] : 1) * (color && k < width ? color[Math.floor(i / 4) * width + k] : 1));
  });
}

export function inPlace(part: Part) {
  const { placement: { x, y, z, origin }, position, normal } = part;
  const { cross, dot } = vectors, a = cross(y, z), b = cross(z, x), c = cross(x, y);
  const mirrored = dot(x, a) < 0;
  const moved = new Float32Array(position.length), sides = new Float32Array(position.length);
  for (let i = 0; i < position.length; i += 3) {
    for (let k = 0; k < 3; k++) {
      moved[i + k] = origin[k] + x[k] * position[i] + y[k] * position[i + 1] + z[k] * position[i + 2];
      if (normal) sides[i + k] = a[k] * normal[i] + b[k] * normal[i + 1] + c[k] * normal[i + 2];
    }
    if (normal) {
      const length = Math.hypot(sides[i], sides[i + 1], sides[i + 2]) || 1;
      for (let k = i; k < i + 3; k++) sides[k] /= mirrored ? -length : length;
    } else if (i % 9 === 6) {
      const side = face(moved, i - 6);
      for (let k = i - 6; k <= i; k += 3) sides.set(mirrored ? side.map(n => -n) : side, k);
    }
  }
  const reorder = (data: Float32Array, width: number) => {
    if (mirrored) for (let i = width; i < data.length; i += 3 * width) for (let k = i; k < i + width; k++) [data[k], data[k + width]] = [data[k + width], data[k]];
    return data;
  };
  const uv = coordinates(part);
  return { position: reorder(moved, 3), normal: reorder(sides, 3), uv: uv && reorder(uv, 2), color: (tint = true) => reorder(colors(part, tint), 4) };
}

export function face(p: Float32Array, i: number) {
  const u = p[i + 3] - p[i], v = p[i + 4] - p[i + 1], w = p[i + 5] - p[i + 2];
  const a = p[i + 6] - p[i], b = p[i + 7] - p[i + 1], c = p[i + 8] - p[i + 2];
  return vectors.unit([v * c - w * b, w * a - u * c, u * b - v * a]) ?? [0, 0, 0];
}
