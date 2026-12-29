import { dense, any, array, input, node, output, struct, union, type Kind, setting, number, typeOf } from "@gemma/core";
import { canvas, plate, words, type Pen } from "@gemma/ui";
import { column, clamp, equalValues } from "@gemma/core/internal.ts";
import { gather, given, isColor, isRecord, isType, look, measure, pickFrom, shapeOf, tintAt, trouble, typeAt, type Path, type Picked } from "./records.ts";

const width = 296, bar = 32, pitch = 27, rows = 7, strip = 51, lane = 24;
const example = { city: "Oslo", hour: 12, rain: 0.2, wind: 4 };
const selection: readonly Picked[] = [{ port: "rain", path: ["rain"], type: "number", lists: 0 }];
const glass = 8 + rows * pitch, bed = bar + 3 + glass;

const isPath = (path: unknown): path is Path => Array.isArray(path) && path.every(step => step === true || typeof step === "string" || Number.isInteger(step) && step >= 0);
const nameOf = (path: Path) => path.findLast(step => step !== true);
const holder = (path: Path) => path.slice(0, path.findLastIndex(step => step !== true)).findLast(step => typeof step === "string");

function portFor(path: Path, taken: readonly string[]) {
  const clean = (step: string | number) => String(step).replaceAll(".", " ").trim().slice(0, 60).toWellFormed();
  const name = clean(nameOf(path) ?? "value") || "value", above = holder(path);
  const plain = typeof nameOf(path) === "number" && above ? clean(above) + " " + name : name;
  const choices = [plain, ...above ? [clean(above) + " " + name] : []];
  for (let n = 1; ; n++) {
    const free = choices.find(name => !taken.includes(name));
    if (free) return free;
    choices.push(plain + " " + n);
  }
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

export default node({
  name: "Pick",
  settings: {
    picks: setting(any() as Kind<readonly Picked[]>, [], "", { check(picks: readonly Picked[]) {
      const known = Array.isArray(picks) && picks.every(({ port, path, type, lists }) => typeof port === "string" && port && !port.includes(".") &&
        isPath(path) && isType(type) && Number.isInteger(lists) && lists >= 0 && lists < 16);
      if (!known || new Set(picks.map(({ port }) => port)).size < picks.length) throw "Every value that is picked needs a path, a type and a name of its own";
    } }),
    place: setting(any() as Kind<Path>, [], "", { check(path: Path) { if (!isPath(path)) throw "A path is a list of names and places"; } }),
    top: setting(number({ min: 0, step: 1 }), 0),
  },
  inputs: { data: input(union(any(), struct({}), array(struct({}))), null, "The record, or list of records, to take values from.") },
  outputs: ({ picks }) => Object.fromEntries(picks.map(pick => [pick.port, output(shapeOf(typeOf("data"), pick), "The value under this name.", { label: pick.port })])),
  execute: ({ data, picks }) => Object.fromEntries(dense(picks).map(chosen => {
    const pick = given(typeOf("data"), chosen), { port, path: [every, name, ...rest], type, lists } = pick;
    const whole = every === true && typeof name === "string" && !rest.length && !lists && type !== "color" ? column("data", name, type as "any") : null;
    return [port, whole ?? pickFrom(data, pick)];
  })),
  display({ picks: chosen, place: path, top: wanted, data }, last) {
    const shape = typeOf("data"), sample = !shape && !chosen.length;
    if (sample) data = example;
    const picks = sample ? selection : dense(chosen), place = sample ? [] : dense(path);
    const seen = look(data, place), count = seen.steps?.length ?? seen.count ?? 0;
    const most = Math.max(0, count - rows), top = Math.min(Math.floor(wanted), most), right = width - (most ? lane + 8 : 8);
    const deep = seen.place.length > 0, whole = gather(data, seen.place, 1)[0], height = bed + strip * picks.length;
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
        const size = plain(measure(whole, seen.steps?.length)), room = width - Math.min(130, wide(p, size, 13) + 4) - 48;
        if (deep) p.path("M19 10l-6 6 6 6", { stroke: "hand", width: 2 });
        else p.show(!!picked([]), 7, 9, 20, 14, { color: "hand" });
        p.show(route(p, seen.place, 13, room), 32, 0, room, bar, { size: 13, align: "start", color: "quiet" });
        p.show(size, 36 + room, 0, width - room - 48, bar, { size: 13, align: "end", color: "cable" });
        if (!sample) p.rect(0, 0, width, bar, { onPress: deep ? { place: look(data, seen.place.slice(0, -1)).place, top: 0 } : toggle([]) });
      }
      if (!count) p.show(null, 0, bar + 3, width, glass);
      for (let i = 0; i < Math.min(rows, count); i++) {
        const step = seen.steps ? seen.steps[top + i] : top + i, path = [...seen.path, step], tint = tintAt(shape, path, data);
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
        const x = width - 28, start = bar + 30, track = glass - 54, span = Math.max(18, track * rows / count);
        p.rect(x + 8, start, 9, track, "hole");
        p.rect(x + 9, start + top / most * (track - span), 7, span, { radius: 3, fill: "steel" });
        p.rect(x, start, 24, track, { cursor: "ns-resize", onDrag: { top: ({ dy }) => clamp(Math.round(top + dy * most / (track - span)), 0, most) } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "▴" : "▾", x, dir < 0 ? start - 24 : start + track, 24, 24, { color: "quiet", size: 18, onPress: { top: clamp(top + dir, 0, most) } });
      }
      picks.forEach((pick, i) => {
        const { port, path } = pick, y = bed + i * strip + 5, value = sample ? pickFrom(data, pick) : last[port], tint = tintAt(shape, path, data);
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
    return plate(panel);
  },

  description: "Take values out of a record or a list of records",
  tags: ["column", "select", "field", "property", "key", "record", "json", "csv", "data", "extract", "get", "path", "attribute", "table"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 3.6h7M2 9h4.4M2 14.4h7"/><path d="M9.6 9h6.4m-2.6-2.6L16 9l-2.6 2.6" /><circle cx="8" cy="9" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#9bd3a6",
});
