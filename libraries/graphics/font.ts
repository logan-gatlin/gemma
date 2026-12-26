import type { Vector2 } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { readFileSync } from "node:fs";
import { mapped, type Contour, type Knot, type Path } from "./knots.ts";

export interface Glyph {
  glyph: number;
  cluster: number;
  readonly part: number;
  readonly script: string;
  readonly hidden?: boolean;
  readonly missing?: string;
  width?: number;
}
export interface Placed extends Glyph { width: number; advance: number; pen: number; x: number; y: number; on?: { readonly to: number; readonly x: number; readonly y: number } }
type Rule<G> = (glyphs: G[], i: number) => number;
interface Finding {
  seek(glyphs: readonly Glyph[], i: number, step: number, test: (glyph: number) => boolean): number;
  follow(glyphs: readonly Glyph[], i: number, step: number, sets: readonly { has(glyph: number): boolean }[]): number[] | null;
}
type Rules<G> = Readonly<Record<number, (at: number, finding: Finding) => Rule<G>>>;
interface Lookup<G> { readonly rules: readonly Rule<G>[]; skips(glyph: number): number | boolean }
interface Point { readonly x: number; readonly y: number; readonly on: boolean }
export type Weight = keyof typeof files;
export type Font = ReturnType<typeof read>;
const files = { Regular: "NotoSans-Regular.ttf", Medium: "NotoSans-Medium.ttf", Bold: "NotoSans-Bold.ttf" };
export const weights = keysOf(files);

const fonts = new Map<Weight, Font>();
export function font(weight: Weight) {
  let face = fonts.get(weight);
  if (!face) fonts.set(weight, face = read(readFileSync(new URL("./fonts/" + files[weight], import.meta.url))));
  return face;
}

const base = 1, ligature = 2, mark = 3;

function read(bytes: Buffer) {
  const data = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const u8 = (at: number) => data.getUint8(at), u16 = (at: number) => data.getUint16(at), i16 = (at: number) => data.getInt16(at), u32 = (at: number) => data.getUint32(at);
  const tag = (at: number) => String.fromCharCode(u8(at), u8(at + 1), u8(at + 2), u8(at + 3));
  const list = <T>(at: number, count: number, size: number, entry: (at: number, i: number) => T) => Array.from({ length: count }, (_, i) => entry(at + size * i, i));
  const counted = <T>(at: number, entry: (at: number, i: number) => T, size = 2) => list(at + 2, u16(at), size, entry);
  const table = Object.fromEntries(list(12, u16(4), 16, at => [tag(at), u32(at + 8)]));
  const { cmap, head, hhea, hmtx, loca, glyf, GDEF, GSUB, GPOS } = table, os2 = table["OS/2"];

  const codes = new Map<number, number>(), full = list(cmap + 4, u16(cmap + 2), 8, at => cmap + u32(at + 4)).find(at => u16(at) === 12);
  if (!full) throw Error("Unsupported list of characters in the font");
  for (const at of list(full + 16, u32(full + 12), 12, at => at))
    for (let code = u32(at); code <= u32(at + 4); code++) codes.set(code, u32(at + 8) + code - u32(at));

  const widths = u16(hhea + 34), width = (glyph: number) => u16(hmtx + 4 * Math.min(glyph, widths - 1));

  const start = (glyph: number) => glyf + (i16(head + 50) ? u32(loca + 4 * glyph) : 2 * u16(loca + 2 * glyph));
  function draw(glyph: number): Path {
    const at = start(glyph);
    if (at === start(glyph + 1)) return { contours: [] };
    return { contours: i16(at) < 0 ? combined(at + 10) : simple(at + 10, i16(at)) };
  }
  function combined(at: number) {
    const contours: Contour[] = [];
    for (let flags = 32; flags & 32;) {
      flags = u16(at);
      if (!(flags & 2) || flags & 0xc8) throw Error("Unsupported way to put a glyph together");
      const wide = flags & 1, dx = wide ? i16(at + 4) : data.getInt8(at + 4), dy = wide ? i16(at + 6) : data.getInt8(at + 5);
      contours.push(...mapped(draw(u16(at + 2)), [1, 0, 0, 1, dx, dy]).contours);
      at += wide ? 8 : 6;
    }
    return contours;
  }
  function simple(at: number, count: number): Contour[] {
    const ends = list(at, count, 2, u16), total = ends[ends.length - 1] + 1, flags: number[] = [];
    at += 2 * count;
    at += 2 + u16(at);
    while (flags.length < total) {
      const flag = u8(at++);
      flags.push(flag);
      if (flag & 8) for (let more = u8(at++); more; more--) flags.push(flag);
    }
    const axis = (short: number, same: number) => {
      let value = 0;
      return flags.map(flag => {
        if (flag & short) value += flag & same ? u8(at++) : -u8(at++);
        else if (!(flag & same)) value += i16(at), at += 2;
        return value;
      });
    };
    const xs = axis(2, 16), ys = axis(4, 32);
    return ends.map((end, i) => {
      const points: Point[] = [];
      for (let k = i ? ends[i - 1] + 1 : 0; k <= end; k++) points.push({ x: xs[k], y: ys[k], on: (flags[k] & 1) === 1 });
      return { closed: true, knots: knots(points) };
    });
  }
  const outlines = new Map<number, Path>();
  const outline = (glyph: number) => {
    let path = outlines.get(glyph);
    if (!path) outlines.set(glyph, path = draw(glyph));
    return path;
  };

  const coverage = (at: number) => new Map<number, number>(u16(at) === 1 ? counted(at + 2, (at, i) => [u16(at), i])
    : counted(at + 2, at => list(0, u16(at + 2) - u16(at) + 1, 1, (i): Vector2 => [u16(at) + i, u16(at + 4) + i]), 6).flat());
  const classes = (at: number) => new Map<number, number>(u16(at) === 1 ? list(at + 6, u16(at + 4), 2, (entry, i) => [u16(at + 2) + i, u16(entry)])
    : counted(at + 2, at => list(0, u16(at + 2) - u16(at) + 1, 1, (i): Vector2 => [u16(at) + i, u16(at + 4)]), 6).flat());
  const kinds = classes(GDEF + u16(GDEF + 4)), sets = GDEF + u16(GDEF + 12);
  const kind = (glyph: number) => kinds.get(glyph) ?? 0;

  const substitution: Rules<Glyph> = {
    1(at) {
      const from = coverage(at + u16(at + 2)), shift = u16(at) === 1 && i16(at + 4);
      return (glyphs, i) => {
        const k = from.get(glyphs[i].glyph);
        if (k === undefined) return 0;
        glyphs[i].glyph = shift === false ? u16(at + 6 + 2 * k) : glyphs[i].glyph + shift & 0xffff;
        return 1;
      };
    },
    2(at) {
      const from = coverage(at + u16(at + 2));
      return (glyphs, i) => {
        const k = from.get(glyphs[i].glyph);
        if (k === undefined) return 0;
        const into = counted(at + u16(at + 6 + 2 * k), u16);
        glyphs.splice(i, 1, ...into.map(glyph => ({ ...glyphs[i], glyph })));
        return into.length;
      };
    },
    4(at, { follow }) {
      const from = coverage(at + u16(at + 2));
      const choices = counted(at + 4, entry => {
        const set = at + u16(entry);
        return counted(set, entry => ({
          glyph: u16(set + u16(entry)),
          rest: list(set + u16(entry) + 4, u16(set + u16(entry) + 2) - 1, 2, at => new Set([u16(at)])),
        }));
      });
      return (glyphs, i) => {
        for (const { glyph, rest } of choices[from.get(glyphs[i].glyph) ?? -1] ?? []) {
          const used = follow(glyphs, i, 1, rest);
          if (!used) continue;
          const { cluster } = glyphs[i], last = glyphs[used[used.length - 1]].cluster;
          for (const item of glyphs) if (item.cluster > cluster && item.cluster <= last) item.cluster = cluster;
          glyphs[i].glyph = glyph;
          for (const k of used.reverse()) glyphs.splice(k, 1);
          return 1;
        }
        return 0;
      };
    },
    6(at, { follow }) {
      if (u16(at) !== 3) throw Error("Unsupported rule in the font");
      let next = at + 2;
      const sets = () => {
        const found = counted(next, entry => coverage(at + u16(entry)));
        next += 2 + 2 * found.length;
        return found;
      };
      const before = sets(), [first, ...rest] = sets(), after = sets();
      const changes = counted(next, at => ({ k: u16(at), rules: lookup(GSUB, substitution, u16(at + 2)).rules }), 4);
      return (glyphs, i) => {
        const used = first.has(glyphs[i].glyph) && follow(glyphs, i, 1, rest);
        if (!used || !follow(glyphs, used.at(-1) ?? i, 1, after) || !follow(glyphs, i, -1, before)) return 0;
        const places = [i, ...used];
        for (const { k, rules } of changes) rules.some(rule => rule(glyphs, places[k]));
        return places[places.length - 1] - i + 1;
      };
    },
  };

  const anchor = (at: number) => [i16(at + 2), i16(at + 4)];
  function attach(at: number, find: (glyphs: readonly Placed[], i: number) => number, joined = false): Rule<Placed> {
    const marks = coverage(at + u16(at + 2)), hosts = coverage(at + u16(at + 4)), count = u16(at + 6);
    const own = at + u16(at + 8), theirs = at + u16(at + 10);
    return (glyphs, i) => {
      const k = marks.get(glyphs[i].glyph), to = k === undefined ? -1 : find(glyphs, i), host = hosts.get(glyphs[to]?.glyph);
      if (k === undefined || host === undefined) return 0;
      const places = joined ? theirs + u16(theirs + 2 + 2 * host) : theirs, row = joined ? u16(places) - 1 : host;
      const place = u16(places + 2 + 2 * (row * count + u16(own + 2 + 4 * k)));
      if (!place) return 0;
      const [x, y] = anchor(places + place), [mx, my] = anchor(own + u16(own + 4 + 4 * k));
      glyphs[i].on = { to, x: x - mx, y: y - my };
      return 1;
    };
  }
  const letter = (glyphs: readonly Placed[], i: number) => glyphs.findLastIndex(({ glyph }, k) => k < i && kind(glyph) !== mark);
  const placement: Rules<Placed> = {
    2(at, { seek }) {
      const from = coverage(at + u16(at + 2));
      if (u16(at + 4) !== 4 || u16(at + 6)) throw Error("Unsupported rule in the font");
      let between: (k: number, glyph: number, next: number) => number | undefined;
      if (u16(at) === 1) {
        const pairs = counted(at + 8, entry => new Map<number, number>(counted(at + u16(entry), at => [u16(at), i16(at + 2)], 4)));
        between = (k, _, next) => pairs[k].get(next);
      } else {
        const left = classes(at + u16(at + 8)), right = classes(at + u16(at + 10));
        between = (_, glyph, next) => i16(at + 16 + 2 * ((left.get(glyph) ?? 0) * u16(at + 14) + (right.get(next) ?? 0)));
      }
      return (glyphs, i) => {
        const k = from.get(glyphs[i].glyph), next = k === undefined ? -1 : seek(glyphs, i, 1, () => true);
        if (k === undefined || next < 0) return 0;
        const space = between(k, glyphs[i].glyph, glyphs[next].glyph);
        if (space === undefined) return 0;
        glyphs[i].advance += space;
        return 1;
      };
    },
    4: at => attach(at, letter),
    5: at => attach(at, letter, true),
    6: (at, { seek }) => attach(at, (glyphs, i) => seek(glyphs, i, -1, glyph => kind(glyph) === mark)),
  };

  function lookup<G extends Glyph>(table: number, kinds: Rules<G>, index: number): Lookup<G> {
    const lookups = table + u16(table + 8), at = lookups + u16(lookups + 2 + 2 * index);
    const type = u16(at), flags = u16(at + 2), subtables = counted(at + 4, entry => at + u16(entry));
    const only = flags & 16 && coverage(sets + u32(sets + 4 + 4 * u16(at + 6 + 2 * subtables.length)));
    if (flags & ~30) throw Error("Unsupported rule in the font");
    const skips = (glyph: number) => {
      const own = kind(glyph);
      return own === mark ? (flags & 8) > 0 || only && !only.has(glyph) : own === base && flags & 2 || own === ligature && flags & 4;
    };
    const seek: Finding["seek"] = (glyphs, i, step, test) => {
      for (let k = i + step; k >= 0 && k < glyphs.length; k += step) {
        if (skips(glyphs[k].glyph)) continue;
        if (test(glyphs[k].glyph)) return k;
        if (!glyphs[k].hidden) break;
      }
      return -1;
    };
    const follow: Finding["follow"] = (glyphs, i, step, sets) => {
      const places: number[] = [];
      for (const set of sets) {
        i = seek(glyphs, i, step, glyph => set.has(glyph));
        if (i < 0) return null;
        places.push(i);
      }
      return places;
    };
    const rule = kinds[type];
    return { skips, rules: rule ? subtables.map(at => rule(at, { seek, follow })) : [] };
  }

  function steps<G extends Glyph>(table: number, kinds: Rules<G>, features: readonly string[]) {
    const scripts = table + u16(table + 4), list = table + u16(table + 6), found = new Map<number, Set<string>>();
    for (const { script, at } of counted(scripts, at => ({ script: tag(at), at: scripts + u16(at + 4) }), 6))
      for (const index of counted(at + u16(at) + 4, u16)) {
        const record = list + 2 + 6 * index;
        if (features.includes(tag(record))) for (const step of counted(list + u16(record + 4) + 2, u16))
          found.set(step, (found.get(step) ?? new Set<string>()).add(script));
      }
    return [...found].sort(([a], [b]) => a - b).map(([index, scripts]) => ({ scripts, ...lookup(table, kinds, index) }));
  }
  const run = <G extends Glyph>(steps: readonly (Lookup<G> & { readonly scripts: ReadonlySet<string> })[], glyphs: G[]) => {
    for (const { scripts, skips, rules } of steps)
      for (let i = 0; i < glyphs.length;) {
        let used = 0;
        if (scripts.has(glyphs[i].script) && !skips(glyphs[i].glyph)) for (const rule of rules) if (used = rule(glyphs, i)) break;
        i += used || 1;
      }
  };
  const replacing = steps(GSUB, substitution, ["ccmp", "locl"]), placing = steps(GPOS, placement, ["kern", "mark", "mkmk"]);

  return {
    em: u16(head + 18), ascent: i16(hhea + 4), descent: i16(hhea + 6), xHeight: i16(os2 + 86), capHeight: i16(os2 + 88),
    glyph: (character: string) => codes.get(character.codePointAt(0) ?? 0),
    width, outline,
    shape(given: readonly Glyph[]) {
      const kept = [...given];
      run(replacing, kept);
      const glyphs = kept.filter(glyph => !glyph.hidden).map((item): Placed => {
        const wide = kind(item.glyph) === mark ? 0 : item.width ?? width(item.glyph);
        return { ...item, width: wide, advance: wide, pen: 0, x: 0, y: 0 };
      });
      run(placing, glyphs);
      let pen = 0;
      for (const item of glyphs) {
        const { on } = item, host = on && glyphs[on.to];
        item.pen = pen;
        item.x = host ? host.x + on.x : pen;
        item.y = host ? host.y + on.y : 0;
        pen += item.advance;
      }
      return glyphs;
    },
  };
}

function knots(points: readonly Point[]) {
  const all = points.flatMap((point, i) => {
    const before = points[(i || points.length) - 1];
    return point.on || before.on ? [point] : [{ x: (point.x + before.x) / 2, y: (point.y + before.y) / 2, on: true }, point];
  });
  return all.flatMap((point, i): Knot[] => {
    if (!point.on) return [];
    const toward = ({ x, y, on }: Point): Vector2 => on ? [0, 0] : [(x - point.x) * 2 / 3, (y - point.y) * 2 / 3];
    return [[point.x, point.y, ...toward(all[(i + 1) % all.length]), ...toward(all[(i || all.length) - 1])]];
  }).reverse();
}
