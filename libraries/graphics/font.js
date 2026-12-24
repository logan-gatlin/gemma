import { readFileSync } from "node:fs";
import { transform } from "./knots.js";

const files = { Regular: "NotoSans-Regular.ttf", Medium: "NotoSans-Medium.ttf", Bold: "NotoSans-Bold.ttf" };
export const weights = Object.keys(files);

const fonts = new Map();
export function font(weight) {
  if (!fonts.has(weight)) fonts.set(weight, read(readFileSync(new URL("./fonts/" + files[weight], import.meta.url))));
  return fonts.get(weight);
}

const base = 1, ligature = 2, mark = 3;

function read(bytes) {
  const data = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const u8 = at => data.getUint8(at), u16 = at => data.getUint16(at), i16 = at => data.getInt16(at), u32 = at => data.getUint32(at);
  const tag = at => String.fromCharCode(u8(at), u8(at + 1), u8(at + 2), u8(at + 3));
  const list = (at, count, size, entry) => Array.from({ length: count }, (_, i) => entry(at + size * i, i));
  const counted = (at, entry = u16, size = 2) => list(at + 2, u16(at), size, entry);
  const table = Object.fromEntries(list(12, u16(4), 16, at => [tag(at), u32(at + 8)]));
  const { cmap, head, hhea, hmtx, loca, glyf, GDEF, GSUB, GPOS } = table, os2 = table["OS/2"];

  const codes = new Map(), full = list(cmap + 4, u16(cmap + 2), 8, at => cmap + u32(at + 4)).find(at => u16(at) === 12);
  for (const at of list(full + 16, u32(full + 12), 12, at => at))
    for (let code = u32(at); code <= u32(at + 4); code++) codes.set(code, u32(at + 8) + code - u32(at));

  const widths = u16(hhea + 34), width = glyph => u16(hmtx + 4 * Math.min(glyph, widths - 1));

  const start = glyph => glyf + (i16(head + 50) ? u32(loca + 4 * glyph) : 2 * u16(loca + 2 * glyph));
  function draw(glyph) {
    const at = start(glyph);
    if (at === start(glyph + 1)) return { contours: [] };
    return { contours: i16(at) < 0 ? combined(at + 10) : simple(at + 10, i16(at)) };
  }
  function combined(at) {
    const contours = [];
    for (let flags = 32; flags & 32;) {
      flags = u16(at);
      if (!(flags & 2) || flags & 0xc8) throw Error("Unsupported way to put a glyph together");
      const wide = flags & 1, dx = wide ? i16(at + 4) : data.getInt8(at + 4), dy = wide ? i16(at + 6) : data.getInt8(at + 5);
      contours.push(...transform(draw(u16(at + 2)), [1, 0, 0, 1, dx, dy]).contours);
      at += wide ? 8 : 6;
    }
    return contours;
  }
  function simple(at, count) {
    const ends = list(at, count, 2, u16), total = ends.at(-1) + 1, flags = [];
    at += 2 * count;
    at += 2 + u16(at);
    while (flags.length < total) {
      const flag = u8(at++);
      flags.push(flag);
      if (flag & 8) for (let more = u8(at++); more; more--) flags.push(flag);
    }
    const axis = (short, same) => {
      let value = 0;
      return flags.map(flag => {
        if (flag & short) value += flag & same ? u8(at++) : -u8(at++);
        else if (!(flag & same)) value += i16(at), at += 2;
        return value;
      });
    };
    const xs = axis(2, 16), ys = axis(4, 32);
    return ends.map((end, i) => {
      const points = [];
      for (let k = i ? ends[i - 1] + 1 : 0; k <= end; k++) points.push({ x: xs[k], y: ys[k], on: (flags[k] & 1) === 1 });
      return { closed: true, knots: knots(points) };
    });
  }
  const outlines = new Map();
  const outline = glyph => {
    if (!outlines.has(glyph)) outlines.set(glyph, draw(glyph));
    return outlines.get(glyph);
  };

  const coverage = at => new Map(u16(at) === 1 ? counted(at + 2, (at, i) => [u16(at), i])
    : counted(at + 2, at => list(0, u16(at + 2) - u16(at) + 1, 1, i => [u16(at) + i, u16(at + 4) + i]), 6).flat());
  const classes = at => new Map(u16(at) === 1 ? list(at + 6, u16(at + 4), 2, (entry, i) => [u16(at + 2) + i, u16(entry)])
    : counted(at + 2, at => list(0, u16(at + 2) - u16(at) + 1, 1, i => [u16(at) + i, u16(at + 4)]), 6).flat());
  const kinds = classes(GDEF + u16(GDEF + 4)), sets = GDEF + u16(GDEF + 12);
  const kind = glyph => kinds.get(glyph) ?? 0;

  const substitution = {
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
        const into = counted(at + u16(at + 6 + 2 * k));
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
        for (const { glyph, rest } of choices[from.get(glyphs[i].glyph)] ?? []) {
          const used = follow(glyphs, i, 1, rest);
          if (!used) continue;
          const { cluster } = glyphs[i], last = glyphs[used.at(-1)].cluster;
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
      const changes = counted(next, at => [u16(at), lookup(GSUB, u16(at + 2)).rules], 4);
      return (glyphs, i) => {
        const used = first.has(glyphs[i].glyph) && follow(glyphs, i, 1, rest);
        if (!used || !follow(glyphs, used.at(-1) ?? i, 1, after) || !follow(glyphs, i, -1, before)) return 0;
        const places = [i, ...used];
        for (const [k, rules] of changes) rules.some(rule => rule(glyphs, places[k]));
        return places.at(-1) - i + 1;
      };
    },
  };

  const anchor = at => [i16(at + 2), i16(at + 4)];
  function attach(at, find, joined = false) {
    const marks = coverage(at + u16(at + 2)), hosts = coverage(at + u16(at + 4)), count = u16(at + 6);
    const own = at + u16(at + 8), theirs = at + u16(at + 10);
    return (glyphs, i) => {
      const k = marks.get(glyphs[i].glyph), to = k === undefined ? -1 : find(glyphs, i), host = hosts.get(glyphs[to]?.glyph);
      if (host === undefined) return 0;
      const places = joined ? theirs + u16(theirs + 2 + 2 * host) : theirs, row = joined ? u16(places) - 1 : host;
      const place = u16(places + 2 + 2 * (row * count + u16(own + 2 + 4 * k)));
      if (!place) return 0;
      const [x, y] = anchor(places + place), [mx, my] = anchor(own + u16(own + 4 + 4 * k));
      glyphs[i].on = { to, x: x - mx, y: y - my };
      return 1;
    };
  }
  const letter = (glyphs, i) => glyphs.findLastIndex(({ glyph }, k) => k < i && kind(glyph) !== mark);
  const placement = {
    2(at, { seek }) {
      const from = coverage(at + u16(at + 2));
      if (u16(at + 4) !== 4 || u16(at + 6)) throw Error("Unsupported rule in the font");
      const pairs = u16(at) === 1 && counted(at + 8, entry => new Map(counted(at + u16(entry), at => [u16(at), i16(at + 2)], 4)));
      const [left, right] = pairs ? [] : [classes(at + u16(at + 8)), classes(at + u16(at + 10))];
      return (glyphs, i) => {
        const k = from.get(glyphs[i].glyph), next = k === undefined ? -1 : seek(glyphs, i, 1, () => true);
        if (next < 0) return 0;
        const { glyph } = glyphs[next], space = pairs ? pairs[k].get(glyph)
          : i16(at + 16 + 2 * ((left.get(glyphs[i].glyph) ?? 0) * u16(at + 14) + (right.get(glyph) ?? 0)));
        if (space === undefined) return 0;
        glyphs[i].advance += space;
        return 1;
      };
    },
    4: at => attach(at, letter),
    5: at => attach(at, letter, true),
    6: (at, { seek }) => attach(at, (glyphs, i) => seek(glyphs, i, -1, glyph => kind(glyph) === mark)),
  };

  function lookup(table, index) {
    const lookups = table + u16(table + 8), at = lookups + u16(lookups + 2 + 2 * index);
    const type = u16(at), flags = u16(at + 2), subtables = counted(at + 4, entry => at + u16(entry));
    const only = flags & 16 && coverage(sets + u32(sets + 4 + 4 * u16(at + 6 + 2 * subtables.length)));
    if (flags & ~30) throw Error("Unsupported rule in the font");
    const skips = glyph => {
      const own = kind(glyph);
      return own === mark ? (flags & 8) > 0 || only && !only.has(glyph) : own === base && flags & 2 || own === ligature && flags & 4;
    };
    const seek = (glyphs, i, step, test) => {
      for (let k = i + step; k >= 0 && k < glyphs.length; k += step) {
        if (skips(glyphs[k].glyph)) continue;
        if (test(glyphs[k].glyph)) return k;
        if (!glyphs[k].hidden) break;
      }
      return -1;
    };
    const follow = (glyphs, i, step, sets) => {
      const places = [];
      for (const set of sets) {
        i = seek(glyphs, i, step, glyph => set.has(glyph));
        if (i < 0) return null;
        places.push(i);
      }
      return places;
    };
    const rule = (table === GSUB ? substitution : placement)[type];
    return { skips, rules: rule ? subtables.map(at => rule(at, { seek, follow })) : [] };
  }

  function steps(table, features) {
    const scripts = table + u16(table + 4), list = table + u16(table + 6), found = new Map();
    for (const [script, at] of counted(scripts, at => [tag(at), scripts + u16(at + 4)], 6))
      for (const index of counted(at + u16(at) + 4)) {
        const record = list + 2 + 6 * index;
        if (features.includes(tag(record))) for (const step of counted(list + u16(record + 4) + 2))
          found.set(step, (found.get(step) ?? new Set()).add(script));
      }
    return [...found].sort(([a], [b]) => a - b).map(([index, scripts]) => ({ scripts, ...lookup(table, index) }));
  }
  const run = (steps, glyphs) => {
    for (const { scripts, skips, rules } of steps)
      for (let i = 0; i < glyphs.length;) {
        let used = 0;
        if (scripts.has(glyphs[i].script) && !skips(glyphs[i].glyph)) for (const rule of rules) if (used = rule(glyphs, i)) break;
        i += used || 1;
      }
  };
  const replacing = steps(GSUB, ["ccmp", "locl"]), placing = steps(GPOS, ["kern", "mark", "mkmk"]);

  return {
    em: u16(head + 18), ascent: i16(hhea + 4), descent: i16(hhea + 6), xHeight: i16(os2 + 86), capHeight: i16(os2 + 88),
    glyph: character => codes.get(character.codePointAt(0)),
    width, outline,
    shape(glyphs) {
      run(replacing, glyphs = [...glyphs]);
      glyphs = glyphs.filter(glyph => !glyph.hidden);
      for (const item of glyphs) item.advance = item.width = kind(item.glyph) === mark ? 0 : item.width ?? width(item.glyph);
      run(placing, glyphs);
      let pen = 0;
      for (const item of glyphs) {
        const host = glyphs[item.on?.to];
        item.pen = pen;
        item.x = host ? host.x + item.on.x : pen;
        item.y = host ? host.y + item.on.y : 0;
        pen += item.advance;
      }
      return glyphs;
    },
  };
}

function knots(points) {
  const all = points.flatMap((point, i) => {
    const before = points.at(i - 1);
    return point.on || before.on ? [point] : [{ x: (point.x + before.x) / 2, y: (point.y + before.y) / 2, on: true }, point];
  });
  return all.flatMap((point, i) => {
    if (!point.on) return [];
    const toward = ({ x, y, on }) => on ? [0, 0] : [(x - point.x) * 2 / 3, (y - point.y) * 2 / 3];
    return [[point.x, point.y, ...toward(all[(i + 1) % all.length]), ...toward(all.at(i - 1))]];
  }).reverse();
}
