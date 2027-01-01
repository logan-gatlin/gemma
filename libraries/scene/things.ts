import { rgba, type Bounds, type Mesh, type Numbers, type Picture, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, light, memo, vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { longestOf, simplified, type Level } from "./coarse.ts";
import { boxOf, geometryOf, isMesh, placedOf, recipeOf, type Geometry, type Solid } from "./copies.ts";
import { divided, dotsOf } from "./dots.ts";
import { fineOf, reliefOf, type Wrapping } from "./bumps.ts";
import { linesOf } from "./lines.ts";
import { globeStep } from "./recipe.ts";
import { guessOf, isClosed, isFaint, surfaceOf, type Surfaced } from "./surface.ts";
import { three } from "@gemma/graphics/matrices.ts";
import type { Data, Inner } from "@gemma/graphics/pass.ts";
import type { Laid } from "./laid.ts";
import { program } from "./shades.ts";
import { materials, type Material, type Shader } from "./shapes.ts";
import type { View } from "./view.ts";

interface Body {
  readonly vertex: string; readonly count: number; readonly width: number; readonly copies: number; readonly columns: Readonly<Record<keyof Surfaced["columns"], Data | null>>;
  readonly splats?: ReturnType<typeof dotsOf>["splats"]; readonly spots?: Data; readonly laid?: Laid; readonly levels?: readonly Level[]; readonly soup?: Surfaced; readonly guessed?: boolean;
  readonly each?: boolean; readonly wires?: readonly (Data | null)[]; readonly args?: Data; readonly line?: Numbers; readonly least?: number;
  readonly whole: Bounds | null; readonly box: Bounds | null; readonly faint: boolean; readonly clear: boolean;
}
export interface Part extends Body {
  readonly shader: Shader; readonly globe: boolean; readonly art: Picture | null; readonly fine: Picture | Inner | null; readonly relief: Picture | Inner | null; readonly wrapped: Wrapping; readonly bare: boolean; readonly soft: boolean; readonly closed: boolean; readonly cut: boolean; readonly flat: boolean; readonly veiled: boolean;
  readonly core: Vector3; readonly half: Vector3; readonly middle: Vector3; readonly reach: Vector3; readonly items: number[];
  faint: boolean; first: number; instances: number; longest?: number;
}
export type Objects = readonly (Solid | null)[];
export type Arranged = ReturnType<typeof arrange>;
const { abs, hypot, max, min, sqrt } = Math, { cross, dot } = vectors;
const clay = materials.from({ tint: rgba(0.84, 0.84, 0.82) }), white = materials.from(), up: Vector3 = [0, 0, 1], once: Vector2 = [1, 1], widest = 1e30;
export const row = 32;
export const finest = 1.5, marks = { soft: 1, art: 2, closed: 4, fine: 8, relief: 16, globe: 32 };

export const lit = (n: number) => light.linear(max(0, n));

const middleOf = (box: Bounds) => three(k => (box[k][0] + box[k][1]) / 2), reachOf = (box: Bounds) => three(k => (box[k][1] - box[k][0]) / 2);

export const sameList = (a: readonly unknown[] | null | undefined, b: readonly unknown[] | null | undefined) => a === b || !!a && !!b && a.length === b.length && a.every((item, i) => item === b[i]);
const alike = (a: Shader, b: Shader) => a === b || a.source === b.source && sameList(a.numbers, b.numbers)
  && sameList(a.images.map(item => item?.picture), b.images.map(item => item?.picture)) && sameList(a.lists.map(list => list?.numbers), b.lists.map(list => list?.numbers));

const round = { vertex: "gemmaDot", each: true, count: 6, width: 4 }, stroke = { vertex: "gemmaStroke", each: true, count: 6, width: 4 };
const baseOf = (mesh: Mesh) => recipeOf(mesh)?.base ?? mesh;
function bodyOf(geometry: Geometry, last: Geometry | null): Body & { closed?(): boolean } {
  if ("links" in geometry) {
    const { count, box, ...made } = linesOf(geometry);
    return { ...stroke, ...made, copies: count, whole: box, box };
  }
  if (!isMesh(geometry)) {
    const { count, box, ...made } = dotsOf(geometry);
    return { ...round, ...made, copies: count, whole: box, box };
  }
  const recipe = recipeOf(geometry), base = baseOf(geometry), drawn = recipe?.laid.drawn, guess = about(base).vertices ? guessOf(base, last && isMesh(last) ? baseOf(last) : null) : null;
  return {
    ...simplified(surfaceOf(base)), soup: surfaceOf(base), vertex: "gemmaPlace", spots: drawn?.spots, laid: recipe?.laid, copies: recipe?.count ?? 1, guessed: !!guess,
    whole: guess && recipe ? recipe.laid.span(guess) : guess ?? boxOf(geometry), box: guess ?? boxOf(base),
    faint: !!drawn?.faint || isFaint(base), clear: !!drawn?.clear, closed: () => isClosed(base),
  };
}

const pictureIn = (value: number | Picture | undefined) => typeof value === "object" ? value : undefined;
const wrapping = (geometry: Geometry, material?: Material): Wrapping => isMesh(geometry) && globeStep(geometry) ? "across" : !!material?.repeat;
const bumpsOf = (wrap: Wrapping, material: Partial<Material> = {}) => ({
  fine: fineOf(wrap)(material.normalMap, pictureIn(material.roughness)), relief: reliefOf(wrap)(material.heightMap, pictureIn(material.metal)),
});
export const paintsOf = memo((thing: Solid) => {
  const { geometry, material } = placedOf(thing);
  if (!material) return [];
  const { fine, relief } = bumpsOf(wrapping(geometry, material), material), { image, shader } = material;
  return [image, fine, relief, ...shader?.images.map(item => item?.picture) ?? []].filter(picture => !!picture);
});
function groupOf(groups: Map<Geometry, Part[]>, geometry: Geometry, last: Geometry | null, material: Material | undefined, usual: Shader, called: (index: number) => string, index: number) {
  let known = groups.get(geometry);
  if (!known) groups.set(geometry, known = []);
  const shader = material?.shader ?? usual, bare = material?.alpha === "Shadow" && isMesh(geometry), clear = !bare && !!material && material.tint[3] < 1;
  const art = !bare && material?.image || null, soft = material?.alpha === "Blend", wrapped = wrapping(geometry, material);
  const { fine, relief } = bumpsOf(wrapped, bare ? undefined : material);
  let group = known.find(g => !g.spots && !g.each && alike(g.shader, shader) && g.art === art && g.fine === fine && g.relief === relief && g.wrapped === wrapped && g.soft === soft && g.clear === clear && g.bare === bare);
  if (!group) {
    const body = bodyOf(geometry, last), { columns, each: flat = false, wires, whole, box } = body;
    if (!box || !whole) return null;
    if ((art || fine || relief) && wires) throw called(index) + " is lines, and lines take no picture.";
    const mapped = !!(art || fine || relief) || /\.\s*uv\b/.test(program(shader.source).bare);
    if (mapped && !columns.uv && !flat) throw called(index) + " needs UVs for its material.";
    const faint = clear || !bare && body.faint, blends = soft && (!!art || !flat);
    known.push(group = {
      ...body, globe: mapped && wrapped === "across", shader, art, fine, relief, wrapped, bare, soft: blends, faint, clear: clear || !bare && body.clear, closed: faint && !blends && !art && !flat && !!body.closed?.(), items: [], first: 0, instances: 0,
      cut: !!art || faint || flat, veiled: faint || blends && !!art, core: middleOf(whole), half: reachOf(whole), middle: middleOf(box), reach: reachOf(box),
      flat: !flat && !body.spots && !body.guessed && box.some(([low, high]) => low === high),
    });
  }
  return group;
}

function place(data: Float32Array, at: number, { x, y, z = up, origin }: Transform, eye: Vector3, { core: [cx, cy, cz], half: [hx, hy, hz] }: Part, middle: number[], reach: number[]) {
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

function finish(data: Float32Array, at: number, { soft, art, fine, relief, closed, globe, columns, spots, each, line = [], middle, reach }: Part, material: Material | undefined, index: number) {
  const { tint, roughness, metal, height, repeat } = material ?? (columns.color || spots || each ? white : clay);
  data[at + 3] = index + 1;
  data[at + 7] = typeof roughness === "number" ? max(0.045, min(1, roughness)) : 1;
  data[at + 11] = typeof metal === "number" ? clamp(metal) : 1;
  data[at + 15] = marks.soft * Number(soft) + marks.art * Number(!!art) + marks.closed * Number(closed) + marks.fine * Number(!!fine) + marks.relief * Number(!!relief)
    + marks.globe * Number(globe);
  data[at + 19] = clamp(tint[3]);
  for (let k = 0; k < 3; k++) {
    data[at + 16 + k] = lit(tint[k]);
    data[at + 20 + k] = middle[k];
    data[at + 24 + k] = reach[k];
    data[at + 28 + k] = line[k] ?? 0;
  }
  [data[at + 23], data[at + 27]] = repeat ?? once;
  data[at + 31] = height;
}

const solid = ([a, b, c = 0]: Numbers): Vector3 => [a, b, c], spread = ({ x, y }: Transform) => sqrt(hypot(...cross(solid(x), solid(y))));

const isThere = (geometry: Geometry) => isMesh(geometry) ? about(geometry).vertices > 0 : "links" in geometry || geometry.length > 0;
export function arrange(objects: Objects, last: Objects | null | undefined, usual: Shader, { eye, forward }: Pick<View, "eye" | "forward">, pixels: (depth: number) => number, { least = 0, called = () => "An object" }: { readonly least?: number; readonly called?: (index: number) => string } = {}) {
  const groups = new Map<Geometry, Part[]>(), low = [Infinity, Infinity, Infinity], high = low.map(n => -n), span = [Infinity, -Infinity];
  objects.forEach((item, index) => {
    if (!item) return;
    const { geometry, material } = placedOf(item), old = last?.[index];
    if (!isThere(geometry)) return;
    const shapes = isMesh(geometry) || "links" in geometry ? [geometry] : divided(geometry);
    for (const shape of shapes) groupOf(groups, shape, old ? geometryOf(old) : null, material, usual, called, index)?.items.push(index);
  });
  const parts = groups.values().toArray().flat(), things = new Float32Array(new SharedArrayBuffer(4 * row * max(1, parts.reduce((n, part) => n + part.items.length, 0)))), rooms: number[] = [];
  const middle = [0, 0, 0], reach = [0, 0, 0], away = forward.map(abs);
  let count = 0;
  for (const part of parts) {
    part.first = count;
    for (const index of part.items) {
      const { placement, material } = placedOf(objects[index]!), at = row * count;
      if (!place(things, at, placement, eye, part, middle, reach)) continue;
      if (part.levels) part.longest = max(part.longest ?? 0, longestOf(placement) * (part.laid?.sizes.longest ?? 1));
      const depth = dot(middle, forward), deep = dot(reach, away);
      finish(things, at, part, material, index);
      span[0] = min(span[0], depth - deep);
      span[1] = max(span[1], depth + deep);
      if (part.least !== undefined && least < finest) part.faint ||= part.least * spread(placement) * pixels(depth + deep) < finest;
      for (let k = 0; k < 3; k++) {
        low[k] = min(low[k], middle[k] - reach[k]);
        high[k] = max(high[k], middle[k] + reach[k]);
      }
      rooms.push(...middle, ...reach);
      count++;
    }
    part.instances = (count - part.first) * part.copies;
  }
  const clouds = parts.flatMap(({ instances, first, splats, columns: { position, color } }) =>
    splats && instances && position ? [{ ...splats, first, count: instances, position, color }] : []);
  return { parts: parts.filter(part => part.instances && !part.splats), clouds, things, rooms, low, high, span, guessed: parts.some(part => part.guessed) };
}
