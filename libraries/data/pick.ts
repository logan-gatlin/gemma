import { string, choice, gp, dense, any, array, boolean, input, node, output, struct, union, type Kind, setting, number, typeOf } from "@gemma/core";
import { canvas, plate, words, type Pen } from "@gemma/ui";
import { column, clamp, diagram, equalValues, forward, recordPage, scrollPicture, type RecordFields, type RecordSample } from "@gemma/core/internal.ts";
import { gather, given, isColor, isRecord, pickType, look, measure, pickFrom, shapeOf, tintAt, trouble, typeAt, type Path, type Picked } from "./records.ts";

const width = 296, bar = 32, pitch = 27, rows = 7, strip = 51, lane = 24;
const example = { city: "Oslo", hour: 12, rain: 0.2, wind: 4 };
const selection: readonly Picked[] = [{ port: "rain", path: ["rain"], type: "number", lists: 0 }];
const glass = 8 + rows * pitch, bed = bar + 3 + glass;

const pathType = array(union(string(), number({ min: 0, step: 1 }), choice(true)));
const nameOf = (path: Path) => path.findLast(step => step !== true);
const holder = (path: Path) => path.slice(0, path.findLastIndex(step => step !== true)).findLast(step => typeof step === "string");

function portFor(path: Path, taken: readonly string[]) {
  const clean = (step: string | number) => String(step).replaceAll(".", " ").trim().slice(0, 60).toWellFormed();
  const name = clean(nameOf(path) ?? "value") || "value", above = holder(path);
  const plain = typeof nameOf(path) === "number" && above ? clean(above) + " " + name : name;
  const safe = (key: string) => key === "error" || key.startsWith(">") ? "value " + key : key;
  const base = safe(plain), qualified = above && safe(clean(above) + " " + name);
  if (!taken.includes(base)) return base;
  if (qualified && !taken.includes(qualified)) return qualified;
  let n = 1;
  while (taken.includes(base + " " + n)) n++;
  return base + " " + n;
}

const plain = (text: string) => text.slice(0, 100).toWellFormed();
const wide = (p: Pen, text: string, size: number) => p.show(plain(text), 0, 0, undefined, 18, { size, opacity: 0 }).box[2];

function route(p: Pen, path: Path, size: number, room: number) {
  const names = path.filter(step => step !== true).map(String), parts = names.map(name => name.length > 36 ? name.slice(0, 35).toWellFormed() + "…" : name);
  let from = 0;
  const written = () => (from ? "… › " : "") + parts.slice(from).join(" › ");
  while (from < parts.length - 1 && wide(p, written(), size) > room) from++;
  return plain(written()) || "Everything";
}

const brief = (value: unknown): string => Array.isArray(value) ? `[${list(value, 4)}]` : isRecord(value) ? measure(value) : plain(words(value));
const list = (items: readonly unknown[], most = 8) => items.slice(0, most).map(brief).join(", ") + (items.length > most ? ", …" : "");
const values = (value: unknown) => !Array.isArray(value) ? brief(value) : value.length ? list(value) : measure(value);

interface Glimpse { readonly words?: string; readonly number?: number; readonly inner?: boolean; readonly nested?: boolean; readonly shades?: readonly unknown[] }
function preview(data: unknown, path: Path, tint: ReturnType<typeof tintAt>): Glimpse {
  const found = gather(data, path, 9), first = found.find(value => value !== null && value !== undefined);
  if (first === undefined) return { words: "—" };
  if (tint && !tint.lists) return { inner: true, shades: found };
  if (typeof first === "number" && found.length === 1) return { number: first, words: brief(first) };
  const inner = typeof first === "object", plain = Array.isArray(first) && first.length > 0 && !first.some(item => item !== null && typeof item === "object"), nested = inner && !plain;
  return { inner, nested, words: nested ? measure(first) : list(plain ? first : found) };
}

function swatches(p: Pen, shades: readonly unknown[], x: number, y: number, room: number, start = false) {
  const some = shades.slice(0, Math.max(1, Math.min(8, Math.floor((room + 3) / 23))));
  if (!start) x -= some.length * 23 - 3;
  some.forEach((shade, i) => p.show(isColor(shade) ? shade : null, x + i * 23, y - 7, 20, 14));
}

const across = 3, visible = rows - 1;
interface Page { readonly fields: RecordFields; readonly length: number }
const selected = (picks: readonly Picked[], path: Path) => picks.flatMap(pick => {
  const name = pick.path.at(-1);
  return typeof name === "string" && equalValues(pick.path.slice(0, -1), path) ? [name] : [];
});
function columns(names: readonly string[], picks: readonly Picked[], path: Path, wanted: number) {
  const chosen = selected(picks, path).filter(name => names.includes(name));
  const first = ["position", "color", "opacity"].filter(name => names.includes(name));
  const order = [...new Set([...chosen, ...first, ...names])], most = Math.max(0, order.length - across), left = Math.min(most, Math.floor(wanted));
  return { shown: order.slice(left, left + across), left, most };
}

function windowOf({ length, fields }: Page, picks: readonly Picked[], place: Path, tree: boolean, top: number, left: number) {
  const names = fields.map(([name]) => name), inside = typeof place[1] === "string" && names.includes(place[1]), grid = !tree && !inside;
  const count = Math.min(length, grid ? visible : rows), start = grid ? Math.min(Math.round(top), length - count) : 0;
  const first = Math.min(Math.round(top), Math.max(0, names.length - rows));
  const shown = grid ? columns(names, picks, [true], left).shown : inside ? [place[1]] : names.slice(first, first + rows);
  const show = new Set([...shown, ...picks.map(({ path }) => path[1])]);
  return { start, count, fields: fields.filter(([name]) => show.has(name)) };
}

function sampled(page: Page, sample: RecordSample | null, picks: readonly Picked[], place: Path, tree: boolean, top: number, left: number) {
  const range = windowOf(page, picks, place, tree, top, left);
  return sample && sample.start === range.start && equalValues(sample.fields, range.fields) ? sample.rows.slice(0, range.count) : [];
}

function fromPage(page: NonNullable<ReturnType<typeof recordPage>>, pick: Picked) {
  const { path, type, lists } = pick, [row, name, ...rest] = path;
  if (!path.length || row === true && path.length === 1) {
    if (type === "any" && lists <= (path.length ? 0 : 1)) return forward("data");
    return pickFrom(Array(page.length).fill({}), pick);
  }
  if (typeof row === "string" || typeof row === "number" && row >= page.length) return null;
  const field = path.slice(1).find(step => step !== true);
  const width = page.fields.find(([key]) => key === field)?.[1];
  if (field !== undefined && (typeof field !== "string" || width === undefined)) return pickFrom(Array(page.length).fill({}), pick);
  if (row === true && typeof name === "string" && width !== undefined) {
    const numeric = type === "any" || type === "number";
    const scalar = width === 0 && numeric && !lists;
    const vector = width > 1 && (type === "any" && !lists || numeric && lists === 1 || type === "color" && !lists && width === 4);
    if (!rest.length && (scalar || vector)) {
      const result = page.field(name);
      if (result) return result;
    }
    if (rest.length === 1 && typeof rest[0] === "number" && rest[0] < width && numeric && !lists) {
      const result = page.field(name, rest[0]);
      if (result) return result;
    }
  }
  const value = width === -1 ? "" : width === -2 ? false : width ? Array(width).fill(0) : 0;
  const record = field === undefined ? {} : { [field]: value };
  const example = pickFrom(record, { ...pick, path: path.slice(1) });
  const empty = (item: unknown): boolean => item === null || Array.isArray(item) && item.every(empty);
  if (empty(example)) return row === true ? Array(page.length).fill(example) : example;
  if (typeof row === "number") return pickFrom(page.items(field, row), { ...pick, path: [0, ...path.slice(1)] });
  return pickFrom(page.items(field), pick);
}

function cell(p: Pen, value: unknown, color: boolean, x: number, y: number, room: number) {
  if (color && isColor(value)) return swatches(p, [value], x + room / 2 - 10, y + pitch / 2, room, true);
  const short = (n: number, digits: number) => Math.abs(n) >= 1e5 || n && Math.abs(n) < 0.001 ? n.toExponential(1).replace("e+", "e") : String(Number(n.toPrecision(digits)));
  let text = value == null ? "—" : typeof value === "number" ? short(value, 4) : measure(value);
  if (Array.isArray(value) && value.length && value.length <= 4 && value.every(Number.isFinite)) {
    for (let digits = 4; digits >= 2; digits--) {
      text = value.map(n => short(n, digits)).join(", ");
      if (wide(p, text, 12) <= room) break;
    }
  }
  p.show(text, x, y, room, pitch, { size: 12, color: value == null ? "faint" : "cable" });
}

export default node({
  name: "Pick",
  settings: {
    picks: setting(array(struct({ port: string(), path: pathType, type: pickType, lists: number({ min: 0, max: 15, step: 1 }) })), []),
    place: setting(pathType, []),
    tree: setting(boolean(), false),
    left: setting(number({ min: 0, step: 1 }), 0),
    top: setting(number({ min: 0 }), 0),
  },
  inputs: { data: input(union(any(), struct({}), array(struct({}))), null, "The record, or list of records, to take values from.") },
  outputs({ picks }) {
    if (picks.some(({ port, lists, path }) => !port || port.includes(".") || !Number.isInteger(lists) || path.some(step => typeof step === "number" && !Number.isInteger(step))) ||
      new Set(picks.map(({ port }) => port)).size < picks.length) throw "Every value that is picked needs a path, a type and a name of its own";
    return Object.fromEntries(picks.map(pick => {
      const name = nameOf(pick.path), label = typeof name === "string" && pick.port === "value " + name ? name : pick.port;
      return [pick.port, output(shapeOf(typeOf("data"), pick), "The value under this name.", { label })];
    }));
  },
  execute(givenValues) {
    const { picks: chosen, top, left, tree, place } = givenValues, picks = dense(chosen), page = recordPage("data");
    const output = Object.fromEntries(picks.map(chosen => {
      const pick = given(typeOf("data"), chosen), { port, path: [every, name, ...rest], type, lists } = pick;
      if (page) return [port, fromPage(page, pick)];
      const whole = every === true && typeof name === "string" && !rest.length && !lists && type !== "color" ? column("data", name, type as "any") : null;
      return [port, whole ?? pickFrom(givenValues.data, pick)];
    }));
    if (!page) return { ...output, ".rows": () => null };
    diagram({ fields: page.fields, length: page.length });
    return { ...output, ".rows": () => {
      const { start, count, fields } = windowOf(page, picks, dense(place), tree, top, left);
      return page.read(start, count, fields);
    } };
  },
  display(givenValues, last) {
    const { picks: chosen, place: path, tree, left, top: wanted } = givenValues;
    const shape = typeOf<Kind>("data"), sample = !shape && !chosen.length, page = diagram<Page>();
    const picks = sample ? selection : dense(chosen), place = sample ? [] : dense(path);
    const data: unknown = sample ? example : page ? sampled(page, last[".rows"] as RecordSample | null, picks, place, tree, wanted, left) : givenValues.data;
    const seen = look(data, place), whole = gather(data, seen.place, 1)[0], deep = seen.place.length > 0;
    let names = page && !deep ? page.fields.map(([name]) => name) : seen.steps;
    const branch: Path = page && !deep ? [true] : seen.path;
    if (!page && Array.isArray(whole) && !seen.place.includes(true) && branch.length === seen.place.length + 1) {
      const first = Math.min(Math.round(wanted), Math.max(0, whole.length - visible));
      const shown = whole.slice(first, first + visible).filter(isRecord).flatMap(row => Object.keys(row));
      if (names || shown.length) names = [...new Set([...names ?? [], ...selected(picks, branch), ...shown])];
    }
    const table = names?.length && Array.isArray(whole) && branch.length === seen.place.length + 1 && !seen.place.includes(true) ? whole : undefined;
    const grid = table && !tree ? columns(names!, picks, branch, left) : undefined;
    const length = page?.length ?? table?.length ?? 0, count = grid ? length : names?.length ?? seen.count ?? 0, capacity = grid ? visible : rows;
    const most = Math.max(0, count - capacity), top = Math.min(Math.round(wanted), most), right = width - (most ? lane + 8 : 8);
    const height = bed + strip * picks.length;
    const remove = (port: string) => picks.filter(pick => pick.port !== port);
    const picked = (path: Path) => picks.find(pick => equalValues(pick.path, path));
    const toggle = (path: Path, tint = tintAt(shape, path, data)) => ({ picks: () => {
      const old = picked(path);
      return old ? remove(old.port) : [...picks, { port: portFor(path, picks.map(({ port }) => port)), path, ...typeAt(data, path, tint) }];
    } });
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, bar, "glass");
      p.rect(0, bar + 3, width, glass, "glass");
      if (data != null) {
        const size = table ? length + " × " + names!.length : plain(measure(whole, names?.length));
        const end = width - (table ? 34 : 0) - (grid?.most ? 54 : 0), room = end - Math.min(130, wide(p, size, 13) + 4) - 48;
        if (deep) p.path("M19 10l-6 6 6 6", { stroke: "hand", width: 2 });
        else p.show(!!picked([]), 7, 9, 20, 14, { color: "hand" });
        p.show(route(p, seen.place, 13, room), 32, 0, room, bar, { size: 13, align: "start", color: "quiet" });
        p.show(size, 36 + room, 0, end - room - 48, bar, { size: 13, align: "end", color: "cable" });
        if (!sample) p.rect(0, 0, end, bar, { onPress: deep ? { place: look(data, seen.place.slice(0, -1)).place, top: 0, left: 0 } : toggle([]) });
        if (grid?.most) for (const dir of [-1, 1]) {
          const x = end + (dir < 0 ? 0 : 27), next = clamp(grid.left + dir * across, 0, grid.most);
          p.path(`M${x + 13 - dir * 2} 11l${dir * 5} 5 ${-dir * 5} 5`, { stroke: next === grid.left ? "faint" : "hand", width: 2 });
          if (next !== grid.left) p.rect(x, 0, 27, bar, { onPress: { left: next } });
        }
        if (table) {
          const x = width - 34;
          for (let i = 0; i < 3; i++) {
            const y = 9 + i * 6;
            if (grid) {
              p.rect(x + 7, y, 3, 3, "hand");
              p.rect(x + 13, y, 13, 3, "hand");
            } else for (let j = 0; j < 3; j++) p.rect(x + 7 + j * 7, y, 5, 3, "hand");
          }
          p.rect(x, 0, 34, bar, { onPress: { tree: !tree, top: 0, left: 0 } });
        }
      }
      if (!count) p.show(null, 0, bar + 3, width, glass);
      if (grid && table) {
        const gutter = Math.max(30, 12 + String(top + visible - 1).length * 7);
        const many = Math.min(visible, length), extra = grid.shown.length > 1 && grid.shown.includes("position") ? 40 : 0;
        const span = (right - gutter - extra) / grid.shown.length;
        for (let i = 0; i < many; i++) p.show(String(top + i), 2, bar + 7 + (i + 1) * pitch, gutter - 9, pitch, { align: "end", size: 11, color: "faint" });
        let x = gutter;
        for (const name of grid.shown) {
          const path: Path = [...branch, name], on = !!picked(path), tint = tintAt(shape, path, data), w = span + (name === "position" ? extra : 0);
          p.show(plain(name), x + 2, bar + 6, w - 4, pitch, { size: 12, color: on ? "bright" : "quiet" });
          p.rect(x + 3, bar + 6 + pitch, w - 6, on ? 2 : 1, on ? "hand" : "steel");
          p.rect(x, bar + 3, w, pitch + 4, { onPress: toggle(path, tint) });
          for (let i = 0; i < many; i++) {
            const row = table[(page ? 0 : top) + i];
            cell(p, isRecord(row) && Object.hasOwn(row, name) ? row[name] : null, !!tint && !tint.lists, x + 2, bar + 8 + (i + 1) * pitch, w - 4);
          }
          x += w;
        }
      } else for (let i = 0; i < Math.min(rows, count); i++) {
        const step = names ? names[top + i] : top + i, path = [...branch, step], tint = tintAt(shape, path, data);
        const { inner, nested, number, shades, words = "" } = preview(data, path, tint), y = bar + 7 + i * pitch;
        const name = plain(String(step)), on = !!picked(path), end = right - (inner ? 22 : 2), room = end - 32;
        const part = Math.min(wide(p, name, 13) + 12, Math.max(room * 0.44, room - (shades ? shades.length * 23 : wide(p, words, 13) + 4)));
        p.show(on, 7, y + 6.5, 20, 14, { color: "hand" });
        p.show(name, 32, y, part - 8, pitch, { size: 13, align: "start", color: on ? "bright" : "quiet" });
        if (shades) swatches(p, shades, end, y + pitch / 2, room - part);
        else p.show(number ?? plain(words), 32 + part, y, room - part, pitch, { size: 13, align: "end", color: nested || words === "—" ? "faint" : "cable" });
        if (inner) p.path(`M${right - 12} ${y + 9}l4.5 4.5-4.5 4.5`, { stroke: "hand", width: 2 });
        if (sample) continue;
        const split = nested ? 30 : inner ? right - 24 : right;
        p.rect(3, y, split - 3, pitch, { onPress: toggle(path, tint) });
        if (inner) p.rect(split, y, right - split, pitch, { onPress: { place: path, top: 0 } });
      }
      if (most) {
        const x = width - 28, start = bar + 30, track = glass - 54, span = Math.max(18, track * capacity / count);
        p.rect(x + 8, start, 9, track, "hole");
        p.rect(x + 9, start + top / most * (track - span), 7, span, { radius: 3, fill: "steel" });
        p.rect(x, start, 24, track, { cursor: "ns-resize", onDrag: { top: ({ dy }) => clamp(Math.round(top + dy * most / (track - span)), 0, most) } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "▴" : "▾", x, dir < 0 ? start - 24 : start + track, 24, 24, { color: "quiet", size: 18, onPress: { top: clamp(top + dir, 0, most) } });
      }
      picks.forEach((pick, i) => {
        const { port, path } = pick, y = bed + i * strip + 5, value = sample || page ? pickFrom(data, pick) : last[port], tint = tintAt(shape, path, data);
        const wrong = data == null ? null : trouble(data, given(shape, pick));
        p.rect(0, y, width, strip - 5, "glass");
        if (!sample) p.show("×", 3, y, 27, strip - 5, { size: 18, color: "quiet", onPress: { picks: () => remove(port) } });
        p.show(route(p, path, 12, width - 44), 32, y + 4, width - 44, 16, { size: 12, color: "quiet", align: "start" });
        if (!wrong && value && tint && !tint.lists) swatches(p, gather(data, path, 9), 32, y + 30, width - 44, true);
        else p.show(wrong ?? (typeof value === "number" ? value : plain(values(value))), 32, y + 20, width - 44, 20, {
          color: wrong ? "fault" : value == null ? "faint" : "cable", align: "start", size: 14,
        });
      });
      if (sample) p.rect(0, 0, width, height, { fill: "#13232580", radius: 4 });
    }).ports({ input: "data", at: (bar + 3 + glass / 2) / height });
    if (!sample) picks.forEach(({ port }, i) => panel.ports({ output: port, at: (bed + i * strip + 28) / height }));
    if (most) {
      const list = gp.div().absolute().left(0).top(bar + 3).size(width, glass);
      scrollPicture(list, { top: ({ dy }) => clamp(Math.min(wanted, most) - dy, 0, most) });
      panel.child(list);
    }
    return plate(panel);
  },

  description: "Take values out of a record or a list of records",
  tags: ["column", "select", "field", "property", "key", "record", "json", "csv", "data", "extract", "get", "path", "attribute", "table", "rows", "inspect"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 3.6h7M2 9h4.4M2 14.4h7"/><path d="M9.6 9h6.4m-2.6-2.6L16 9l-2.6 2.6" /><circle cx="8" cy="9" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#9bd3a6",
});
