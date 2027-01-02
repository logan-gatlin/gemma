import { librariesOf, materialLines, objText } from "./model-sources.ts";
import { rgba, type Mesh, type Picture, type Size, type Transform, type Vector2, type Vector4 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { brimOf, damaged, openPly, seatOf, tints, veils, viewOf, type Field } from "./ply.ts";
import { triangles } from "./triangles.ts";
import type { Rig } from "./rig.ts";
import { materials, type Material } from "./shapes.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Load = () => Promise<Uint8Array>;
export interface Pixels extends Size { readonly data: Uint8Array }
export interface Help {
  readonly lacks: Set<unknown>; fetch(uri: string): Promise<Uint8Array>;
  picture(key: unknown, load: Load, opaque?: boolean): Promise<Picture | null>; pixels<T>(key: string, load: Load, use: (pixels: Pixels) => T): Promise<T | null>;
}
export interface Solid { readonly name: string; readonly geometry: Mesh | null; readonly placement?: Transform; readonly material?: Material; readonly rig?: Rig }
interface Looked { tint: Vector4; readonly alpha: "Cutout"; readonly repeat: Vector2; roughness?: number | Picture; metal?: number | Picture; image?: Picture; normalMap?: Picture }
type Triple = readonly [place: number, uv: number, normal: number];
const empty = "This file holds no triangles";
const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);

export function readStl(bytes: Uint8Array, name: string): Solid[] {
  const view = viewOf(bytes), count = bytes.length >= 84 ? view.getUint32(80, true) : -1;
  if (84 + 50 * count !== bytes.length && /^\s*solid/.test(text(bytes.subarray(0, 100)))) return written(text(bytes), name);
  if (count < 0 || 84 + 50 * count > bytes.length) throw damaged;
  if (count > 10_000_000) throw "This model has too many triangles";
  const position = new Float32Array(9 * count);
  for (let i = 0, to = 0; i < count; i++) for (let k = 0; k < 9; k++) position[to++] = view.getFloat32(96 + 50 * i + 4 * k, true);
  if (!position.every(Number.isFinite)) throw damaged;
  return [{ name, geometry: triangles(3 * count, { position: { data: position, width: 3 } }, { unit: 1 }) }];
}

function written(all: string, name: string) {
  return all.split(/^\s*endsolid.*$/m).flatMap(solid => {
    const data = Float32Array.from([...solid.matchAll(/vertex\s+(\S+)\s+(\S+)\s+(\S+)/g)].flatMap(([, ...point]) => point.map(Number)));
    if (data.length % 9 || !data.every(Number.isFinite)) throw damaged;
    return data.length ? [{ name: /^\s*solid[ \t]+(\S.*)$/m.exec(solid)?.[1].trim() ?? name, geometry: triangles(data.length / 3, { position: { data, width: 3 } }, { unit: 1 }) }] : [];
  });
}

export function readPly(bytes: Uint8Array, name: string): Solid[] {
  const { elements, from, written, little } = openPly(bytes), view = viewOf(bytes);
  const stored = elements.reduce((sum, element) => sum + element.fields.length * element.count, 0);
  if (stored > 64_000_000 || stored > bytes.length - from || elements.some(e => e.count && !e.fields.length)) throw damaged;
  let at = from, words = 0;
  const all = written ? text(bytes.subarray(from)).trim().split(/\s+/) : null;
  const next: (kind: Field["kind"]) => number = all ? () => Number(all[words++]) : ([read, size]) => {
    at += size;
    return view[read](at - size, little);
  };
  const columns: Partial<Record<string, Float32Array>> = {}, index: number[] = [];
  try {
    for (const { name, count, fields } of elements) {
      const own = name === "vertex" ? fields.map(field => field.size ? null : columns[field.name] = new Float32Array(count)) : [];
      for (let i = 0; i < count; i++) for (let f = 0; f < fields.length; f++) {
        const { name: property, size, kind } = fields[f];
        if (!size) {
          const n = next(kind), kept = own[f];
          if (kept) kept[i] = n;
          continue;
        }
        const length = next(size), sides = name === "face" && /^vertex_ind/.test(property);
        if (!Number.isSafeInteger(length) || length < 0 || length > bytes.length || sides && index.length + 3 * length > 30_000_006) throw damaged;
        for (let k = 0, first = 0, last = 0; k < length; k++) {
          const n = next(kind);
          if (!sides) continue;
          if (k > 1) index.push(first, last, n);
          if (!k) first = n;
          last = n;
        }
      }
    }
  } catch { throw damaged; }
  const put = (...names: readonly (readonly string[])[]) => {
    const found = names.map(options => options.map(name => columns[name]).find(column => !!column)), width = found.length;
    if (!found.every(column => !!column)) return null;
    const data = new Float32Array(width * found[0].length);
    found.forEach((column, k) => column.forEach((n, i) => { data[width * i + k] = n; }));
    return { data, width, index };
  };
  const place = put(["x"], ["y"], ["z"]);
  if (!place) throw damaged;
  if (!index.length) throw "This file holds only points, no triangles. Point Cloud reads it";
  const fields = elements.find(({ name }) => name === "vertex")?.fields ?? [];
  for (const names of [tints, [veils]]) {
    const seats = names.map(names => seatOf(fields, names)), own = seats.flatMap(seat => columns[fields[seat]?.name] ?? []);
    if (own.length < seats.length) continue;
    const whole = brimOf(fields[seats[0]], own);
    for (const column of own) column.forEach((n, i) => { column[i] = clamp(n / whole); });
  }
  const color = put(...tints, ...seatOf(fields, veils) < 0 ? [] : [veils]);
  return [{ name, geometry: triangles(index.length, {
    position: place, normal: put(["nx"], ["ny"], ["nz"]), uv: put(["s", "u", "texture_u"], ["t", "v", "texture_v"]), color,
  }, { smooth: true }) }];
}

const partOf = () => ({ position: [] as number[], uv: [] as number[], normal: [] as number[], groups: [] as number[] });

export async function readObj(bytes: Uint8Array, name: string, { fetch, picture, lacks }: Pick<Help, "fetch" | "picture" | "lacks">): Promise<Solid[]> {
  const places: number[] = [], uvs: number[] = [], normals: number[] = [], colors: number[] = [];
  const parts = new Map<string, ReturnType<typeof partOf> & { readonly title: string; readonly look: string }>();
  let title = "", look = "", part: ReturnType<typeof partOf> | null = null, group = 0;
  const all = objText(bytes);
  let cornersLeft = 10_000_000;
  const at = (word: string | undefined, count: number) => word ? Number(word) > 0 ? Number(word) - 1 : count + Number(word) : -1;
  for (let from = 0, to; from < all.length; from = to + 1) {
    to = all.indexOf("\n", from);
    if (to < 0) to = all.length;
    const line = all.slice(from, to).trim(), words = line.split(/\s+/), [word] = words;
    if (word === "v") {
      for (let k = 1; k < 4; k++) places.push(Number(words[k]));
      if (words.length > 6) for (let k = 4; k < 7; k++) colors[places.length - 7 + k] = Number(words[k]);
    } else if (word === "vt") uvs.push(Number(words[1]), Number(words[2] ?? 0));
    else if (word === "vn") normals.push(Number(words[1]), Number(words[2]), Number(words[3]));
    else if (word === "f") {
      if (!part) {
        const key = title + "\n" + look, known = parts.get(key) ?? { title, look, ...partOf() };
        parts.set(key, part = known);
      }
      if (words.length < 4) throw damaged;
      if ((cornersLeft -= 3 * (words.length - 3)) < 0) throw "This model has too many triangles";
      const own = part;
      const corners = words.slice(1).map((corner): Triple => {
        const [p, t, n] = corner.split("/");
        return [at(p, places.length / 3), at(t, uvs.length / 2), at(n, normals.length / 3)];
      });
      for (let k = 2; k < corners.length; k++) for (const [p, t, n] of [corners[0], corners[k - 1], corners[k]]) {
        if (!Number.isSafeInteger(p) || p < 0) throw damaged;
        own.position.push(p);
        own.uv.push(t);
        own.normal.push(n);
        own.groups.push(group);
      }
    } else if (word === "o" || word === "g") title = words.slice(1).join(" "), part = null;
    else if (word === "usemtl") look = line.slice(6).trim(), part = null;
    else if (word === "s") group = Number(words[1]) || 0;
  }
  if (!parts.size) throw empty;
  const looks = await looksOf(librariesOf(all), { fetch, picture, lacks }), titles = [...parts.values()].map(({ title }) => title);
  const painted = colors.length === places.length && colors.length > 0;
  return [...parts.values()].map(({ title, look, position, uv, normal, groups }) => ({
    name: (title || name) + (titles.filter(other => other === title).length > 1 ? ", " + look : ""),
    geometry: triangles(position.length, {
      position: { data: places, width: 3, index: position },
      ...(!normal.includes(-1) && { normal: { data: normals, width: 3, index: normal } }),
      ...(!uv.includes(-1) && { uv: { data: uvs, width: 2, index: uv } }),
      ...(painted && { color: { data: colors, width: 3, index: position } }),
    }, { smooth: groups.some(group => !!group), groups }),
    ...(looks.has(look) && { material: materials.from(looks.get(look)) }),
  }));
}

async function looksOf(libraries: readonly string[], { fetch, picture, lacks }: Pick<Help, "fetch" | "picture" | "lacks">) {
  const looks = new Map<string, Looked>(), waits: Promise<void>[] = [];
  for (const library of libraries) {
    let all: string, look: Looked | undefined;
    try { all = text(await fetch(library)); } catch (reason) { lacks.add(reason); continue; }
    for (const { word, rest, map } of materialLines(all)) {
      const [n] = rest.map(Number);
      if (word === "newmtl") looks.set(rest.join(" "), look = { tint: rgba(1, 1, 1), alpha: "Cutout", repeat: [1, 1] });
      if (!look) continue;
      const [r, g, b, a] = look.tint;
      if (word === "Kd") look.tint = [...three(k => clamp(Number(rest[k]) || 0)), a];
      if (word === "d" || word === "Tr") look.tint = [r, g, b, clamp(word === "d" ? Number(rest.at(-1)) : 1 - n)];
      if (word === "Pr") look.roughness = n;
      if (word === "Pm") look.metal = n;
      if (map) {
        const own = look, { file, field } = map;
        waits.push(picture(file, () => fetch(file)).then(image => { if (image) own[field] = image; }));
      }
    }
  }
  await Promise.all(waits);
  return looks;
}
