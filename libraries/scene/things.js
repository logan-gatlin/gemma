import { clamp, light, transforms, vectors } from "@gemma/core";
import { longestOf } from "./coarse.js";
import { boxOf, isMesh, recipeOf } from "./copies.js";
import { dotsOf } from "./dots.js";
import { linesOf } from "./lines.js";
import { guessOf, isClosed, isFaint, surfaceOf } from "./surface.js";
import { welded } from "./weld.js";

const { abs, hypot, max, min, sqrt } = Math, { cross, dot } = vectors;
const clay = [0.84, 0.84, 0.82], white = [1, 1, 1], still = transforms.identity(3), up = [0, 0, 1], widest = 1e30, row = 32;
export const finest = 1.5, marks = { soft: 1, art: 2, closed: 4, repeat: 8 };

export const lit = n => light.linear(max(0, n));

const middleOf = box => box.map(([low, high]) => (low + high) / 2), reachOf = box => box.map(([low, high]) => (high - low) / 2);

export const sameList = (a, b) => a === b || !!a && !!b && a.length === b.length && a.every((item, i) => item === b[i]);
const alike = (a, b) => a === b || a.source === b.source && sameList(a.numbers, b.numbers)
  && sameList(a.images.map(({ picture }) => picture), b.images.map(({ picture }) => picture)) && sameList(a.lists.map(({ numbers }) => numbers), b.lists.map(({ numbers }) => numbers));

const round = { vertex: "gemmaDot", each: true, count: 6, width: 4 }, stroke = { vertex: "gemmaStroke", each: true, count: 6, width: 4 };
const baseOf = geometry => recipeOf(geometry)?.base ?? geometry;
function bodyOf(geometry, last) {
  if (geometry.links) {
    const { count, box, ...made } = linesOf(geometry);
    return { ...stroke, ...made, copies: count, whole: box, box };
  }
  if (!isMesh(geometry)) {
    const { count, box, ...made } = dotsOf(geometry);
    return { ...round, ...made, copies: count, whole: box, box };
  }
  const recipe = recipeOf(geometry), base = baseOf(geometry), drawn = recipe?.laid.drawn, guess = base.vertices ? guessOf(base, last && baseOf(last)) : null;
  return {
    ...welded(surfaceOf(base)), soup: surfaceOf(base), vertex: "gemmaPlace", spots: drawn?.spots, laid: recipe?.laid, copies: recipe?.count ?? 1, guessed: !!guess,
    whole: guess && recipe ? recipe.laid.span(guess) : guess ?? boxOf(geometry), box: guess ?? boxOf(base),
    faint: !!drawn?.faint || isFaint(base), clear: !!drawn?.clear, closed: () => isClosed(base),
  };
}

function groupOf(groups, geometry, last, material, usual, called, index) {
  if (!groups.has(geometry)) groups.set(geometry, []);
  const known = groups.get(geometry), shader = material?.shader ?? usual, bare = material?.alpha === "Shadow" && isMesh(geometry), clear = !bare && (material?.tint[3] ?? 1) < 1;
  const art = !bare && material?.image || null, soft = material?.alpha === "Blend";
  let group = known.find(g => !g.spots && !g.each && alike(g.shader, shader) && g.art === art && g.soft === soft && g.clear === clear && g.bare === bare);
  if (!group) {
    const body = bodyOf(geometry, last), { columns, each: flat = false, wires, whole, box } = body;
    if (!box) return null;
    if (art && wires) throw called(index) + " is lines, and lines take no picture.";
    if ((art || /\.uv\b/.test(shader.source)) && !columns.uv && !flat) throw called(index) + " needs UVs for its material.";
    const faint = clear || !bare && body.faint, blends = soft && (!!art || !flat);
    known.push(group = {
      ...body, shader, art, bare, soft: blends, faint, clear: clear || !bare && body.clear, closed: faint && !blends && !art && !flat && body.closed(), items: [],
      cut: !!art || faint || flat, core: middleOf(whole), half: reachOf(whole), middle: middleOf(box), reach: reachOf(box),
      flat: !flat && !body.spots && !body.guessed && box.some(([low, high]) => low === high),
    });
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

function finish(data, at, { soft, art, closed, columns, spots, each, line = [], middle, reach }, material, index) {
  const tint = material?.tint ?? (columns.color || spots || each ? white : clay), { roughness = 1, metal = 0 } = material ?? {};
  data[at + 3] = index + 1;
  data[at + 7] = max(0.045, min(1, roughness));
  data[at + 11] = clamp(metal);
  data[at + 15] = marks.soft * soft + marks.art * !!art + marks.closed * closed + marks.repeat * !!material?.repeat;
  data[at + 19] = clamp(tint[3] ?? 1);
  for (let k = 0; k < 3; k++) {
    data[at + 16 + k] = lit(tint[k]);
    data[at + 20 + k] = middle[k];
    data[at + 24 + k] = reach[k];
    data[at + 28 + k] = line[k] ?? 0;
  }
}

const spread = ({ x, y }) => sqrt(hypot(...cross([...x, 0].slice(0, 3), [...y, 0].slice(0, 3))));

const geometryAt = item => item?.geometry ?? item;
export function arrange(objects, last, usual, { eye, forward }, pixels, { least = 0, called = () => "An object" } = {}) {
  const groups = new Map(), low = [Infinity, Infinity, Infinity], high = low.map(n => -n), span = [Infinity, -Infinity];
  objects.forEach((item, index) => {
    const geometry = geometryAt(item);
    if (geometry?.vertices || geometry?.length || geometry?.links) groupOf(groups, geometry, geometryAt(last?.[index]), item.material, usual, called, index)?.items.push(index);
  });
  const parts = groups.values().toArray().flat(), things = new Float32Array(new SharedArrayBuffer(4 * row * max(1, objects.length))), rooms = [];
  const middle = [0, 0, 0], reach = [0, 0, 0], away = forward.map(abs);
  let count = 0;
  for (const part of parts) {
    part.first = count;
    for (const index of part.items) {
      const item = objects[index], at = row * count;
      if (!place(things, at, item.placement ?? still, eye, part, middle, reach)) continue;
      if (part.levels) part.longest = max(part.longest ?? 0, longestOf(item.placement ?? still) * (part.laid?.sizes.longest ?? 1));
      const depth = dot(middle, forward), deep = dot(reach, away);
      finish(things, at, part, item.material, index);
      span[0] = min(span[0], depth - deep);
      span[1] = max(span[1], depth + deep);
      if (part.least && least < finest) part.faint ||= part.least * spread(item.placement ?? still) * pixels(depth + deep) < finest;
      for (let k = 0; k < 3; k++) {
        low[k] = min(low[k], middle[k] - reach[k]);
        high[k] = max(high[k], middle[k] + reach[k]);
      }
      rooms.push(...middle, ...reach);
      count++;
    }
    part.instances = (count - part.first) * part.copies;
  }
  return { parts: parts.filter(part => part.instances), things, rooms, low, high, span, guessed: parts.some(part => part.guessed) };
}
