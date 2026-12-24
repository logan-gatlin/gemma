import { light, transforms, vectors } from "@gemma/core";
import { isClosed, isFaint, meshBox, surfaceOf } from "./surface.js";

const { abs, max, min } = Math, { dot } = vectors;
const clay = [0.84, 0.84, 0.82], white = [1, 1, 1], still = transforms.identity(3), up = [0, 0, 1], widest = 1e30, row = 20;
export const marks = { soft: 1, art: 2, around: 4, closed: 8 };

export const lit = n => light.linear(max(0, n));
const portion = n => max(0, min(1, n));

function groupOf(groups, mesh, material, source, index) {
  if (!groups.has(mesh)) groups.set(mesh, []);
  const known = groups.get(mesh), shader = material?.shader?.source ?? source, opacity = material?.tint[3] ?? 1;
  const art = material?.image ?? null, around = material?.environment ?? null, soft = material?.alpha === "Blend", clear = opacity < 1;
  let group = known.find(g => g.shader === shader && g.art === art && g.around === around && g.soft === soft && g.clear === clear);
  if (!group) {
    const surface = surfaceOf(mesh);
    if ((art || /\bmeshUV\b/.test(shader)) && !surface.columns.uv) throw "Object " + index + " needs UVs for its material.";
    const box = meshBox(mesh), core = box.map(([low, high]) => (low + high) / 2), half = box.map(([low, high]) => (high - low) / 2);
    known.push(group = { ...surface, core, half, shader, art, around, soft, clear, faint: clear || isFaint(mesh), items: [] });
  }
  return group;
}

function place(data, at, { x, y, z = up, origin }, eye, { core: [cx, cy, cz], half: [hx, hy, hz] }, middle, reach) {
  let far = 0;
  for (let k = 0; k < 3; k++) {
    const a = x[k] ?? 0, b = y[k] ?? 0, c = z[k], o = (origin[k] ?? 0) - eye[k];
    data[at + k] = a;
    data[at + 4 + k] = b;
    data[at + 8 + k] = c;
    data[at + 12 + k] = o;
    middle[k] = o + a * cx + b * cy + c * cz;
    reach[k] = abs(a) * hx + abs(b) * hy + abs(c) * hz;
    far = max(far, abs(middle[k]) + reach[k]);
  }
  return far < widest;
}

function finish(data, at, { soft, art, around, columns }, material, index, closed) {
  const tint = material?.tint ?? (columns.color ? white : clay), { roughness, metal } = material ?? {};
  data[at + 3] = index + 1;
  data[at + 7] = roughness == null ? -1 : max(0.045, min(1, roughness));
  data[at + 11] = portion(metal ?? 0);
  data[at + 15] = marks.soft * soft + marks.art * !!art + marks.around * !!around + marks.closed * closed;
  for (let k = 0; k < 3; k++) data[at + 16 + k] = lit(tint[k]);
  data[at + 19] = portion(tint[3] ?? 1);
}

export function arrange(objects, source, { eye, forward, near }) {
  const groups = new Map(), low = [Infinity, Infinity, Infinity], high = low.map(n => -n), span = [Infinity, -Infinity];
  objects.forEach((item, index) => {
    const mesh = item.geometry ?? item;
    if (mesh.vertices) groupOf(groups, mesh, item.material, source, index).items.push(index);
  });
  const parts = groups.values().toArray().flat(), things = new Float32Array(new SharedArrayBuffer(4 * row * max(1, objects.length)));
  const middle = [0, 0, 0], reach = [0, 0, 0], away = forward.map(abs);
  let count = 0;
  for (const part of parts) {
    part.first = count;
    for (const index of part.items) {
      const item = objects[index], at = row * count;
      if (!place(things, at, item.placement ?? still, eye, part, middle, reach)) continue;
      const depth = dot(middle, forward), deep = dot(reach, away);
      finish(things, at, part, item.material, index, part.faint && !part.soft && !part.art && depth - deep >= near && isClosed(item.geometry ?? item));
      span[0] = min(span[0], depth - deep);
      span[1] = max(span[1], depth + deep);
      for (let k = 0; k < 3; k++) {
        low[k] = min(low[k], middle[k] - reach[k]);
        high[k] = max(high[k], middle[k] + reach[k]);
      }
      count++;
    }
    part.instances = count - part.first;
  }
  return { parts: parts.filter(part => part.instances), things, low, high, span };
}
