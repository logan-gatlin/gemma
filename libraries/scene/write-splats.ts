import { gzipSync } from "node:zlib";
import { clamp } from "@gemma/core/internal.ts";
import { roomFor } from "./scan.ts";
import { dc } from "./splat-file.ts";
import type { Points } from "./write-cloud.ts";
import { writeSog } from "./sog.ts";

const { abs, cos, log, max, min, PI, round, sin, SQRT2 } = Math;
const byte = (v: number) => round(clamp(v) * 255);
const q = new Float64Array(4);
function quaternion(rotation: Points["rotation"], i: number, flip: boolean, planar: boolean) {
  const at = planar ? i : 3 * i, angle = PI / 360;
  if (!rotation || Number.isNaN(rotation[at])) {
    q.set([1, 0, 0, 0]);
    return;
  }
  const x = planar ? 0 : rotation[at] * angle, y = planar ? 0 : rotation[at + 1] * angle, z = rotation[planar ? at : at + 2] * angle;
  const a = cos(x), b = cos(y), c = cos(z), u = sin(x), v = sin(y), w = sin(z);
  q[0] = a * b * c + u * v * w;
  q[1] = u * b * c - a * v * w;
  q[2] = (a * v * c + u * b * w) * (flip ? -1 : 1);
  q[3] = (a * b * w - u * v * c) * (flip ? -1 : 1);
}

function compress() {
  let largest = 0;
  for (let i = 1; i < 4; i++) if (abs(q[i]) > abs(q[largest])) largest = i;
  let bits = (largest + 3) % 4;
  for (let i = 1; i <= 4; i++) if (i % 4 !== largest) {
    const v = q[i % 4];
    bits = bits << 10 | (v * q[largest] < 0 ? 512 : 0) | round(abs(v) * 511 * SQRT2);
  }
  return bits >>> 0;
}

function header(count: number) {
  const names = ["x", "y", "z", "nx", "ny", "nz", "f_dc_0", "f_dc_1", "f_dc_2", "opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"];
  return "ply\nformat binary_little_endian 1.0\nelement vertex " + count + "\n" + names.map(name => "property float " + name + "\n").join("") + "end_header\n";
}

export async function writeSplats(kind: string, table: Points) {
  const { count, each, xyz, channel, alpha, radius, rotation, low, high } = table;
  const ply = kind === "ply", spz = kind === "spz", sog = kind === "sog", ksplat = kind === "ksplat";
  const prefix = ply ? header(count) : "", stride = ply ? 68 : spz ? 20 : ksplat ? 44 : 32;
  roomFor(count * (sog ? 96 : spz ? 64 : stride));
  const target = sog ? writeSog(table) : null;
  const out = Buffer.alloc(sog ? 0 : prefix.length + stride * count + (spz ? 16 : ksplat ? 5120 : 0));
  let bits = 12, clipped = false;
  if (ply) out.write(prefix);
  if (ksplat) {
    out[1] = 1;
    out.writeUInt32LE(1, 4);
    out.writeUInt32LE(1, 8);
    for (const at of [12, 16, 4096, 4100]) out.writeUInt32LE(count, at);
    out.writeUInt32LE(44 * count, 4124);
    for (let k = 0; k < 3; k++) out.writeFloatLE((low[k] + high[k]) * (k ? -0.5 : 0.5), 24 + 4 * k);
  }
  if (spz) {
    const largest = max(...high, ...low.map(n => -n));
    while (bits && largest * 2 ** bits > 8388607) bits--;
    if (largest * 2 ** bits > 8388607) throw "These coordinates are too large for SPZ. Save the splats as PLY";
    out.write("NGSP");
    out.writeUInt32LE(3, 4);
    out.writeUInt32LE(count, 8);
    out[13] = bits;
  }
  each((i, j) => {
    const at = (ksplat ? 5120 : prefix.length) + j * stride, a = alpha(i);
    quaternion(rotation, i, !spz, table.planar);
    if (target) return target.set(i, j, q);
    for (let k = 0; k < 3; k++) {
      const p = xyz(i, k) * (!spz && k ? -1 : 1), c = channel(i, k), r = radius(i, k);
      if (!(r >= 0 && r < 1e30)) throw "Every splat needs three valid radii";
      if (ply) {
        out.writeFloatLE(p, at + 4 * k);
        out.writeFloatLE((c - 0.5) / dc, at + 24 + 4 * k);
        out.writeFloatLE(log(max(1e-30, r)), at + 40 + 4 * k);
      } else if (spz) {
        const scale = round((log(r) + 10) * 16), value = 0.5 + (c - 0.5) * 0.15 / dc;
        if (scale < 0 || scale > 255 || value < 0 || value > 1) clipped = true;
        out.writeIntLE(round(p * 2 ** bits), 16 + j * 9 + k * 3, 3);
        out[16 + 10 * count + 3 * j + k] = byte(value);
        out[16 + 13 * count + 3 * j + k] = max(0, min(255, scale));
      } else {
        out.writeFloatLE(p, at + 4 * k);
        out.writeFloatLE(r, at + 12 + 4 * k);
        out[at + (ksplat ? 40 : 24) + k] = byte(c);
      }
    }
    if ((kind === "splat" || ksplat) && !out.readFloatLE(at + 12) && !out.readFloatLE(at + 16) && !out.readFloatLE(at + 20)) throw "A splat has no size. Give it a radius before saving";
    if (ply) {
      out.writeFloatLE(log(max(a, 1e-12) / max(1 - a, 1e-12)), at + 36);
      for (let k = 0; k < 4; k++) out.writeFloatLE(q[k], at + 52 + 4 * k);
    } else if (spz) {
      out[16 + 9 * count + j] = byte(a);
      out.writeUInt32LE(compress(), 16 + 16 * count + j * 4);
    } else if (ksplat) {
      out[at + 43] = byte(a);
      for (let k = 0; k < 4; k++) out.writeFloatLE(q[k], at + 24 + k * 4);
    } else {
      out[at + 27] = byte(a);
      for (let k = 0; k < 4; k++) out[at + 28 + k] = min(255, round(128 + q[k] * 128));
    }
  });
  const bytes = target ? await target.finish() : spz ? gzipSync(out) : out;
  const warning = clipped ? "SPZ clipped sizes or colors beyond its range" : (ksplat || kind === "splat") && table.wide ? kind.toUpperCase() + " clips colors outside the display range" : undefined;
  return { bytes, warning };
}
