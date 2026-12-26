import { any, array, equalValues, gp, input, instruments, node, output, struct, ui, union, type Kind, type Press, type Tools, setting, number, typeOf } from "@gemma/core";
import { dense, column } from "@gemma/core/internal.ts";
import { gather, given, isColor, isRecord, isType, look, measure, pickFrom, shapeOf, tintAt, trouble, typeAt, type Path, type Picked } from "./records.ts";

const width = 280, bar = 28, pitch = 22, rows = 7, strip = 46, lane = 14;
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

function route(path: Path, size: number, room: number) {
  const names = path.filter(step => step !== true).map(String), parts = names.map(name => name.length > 36 ? name.slice(0, 35).toWellFormed() + "…" : name);
  let from = 0;
  const written = () => (from ? "… › " : "") + parts.slice(from).join(" › ");
  while (from < parts.length - 1 && instruments.measure(written()) * size > room) from++;
  return written();
}

const brief = (value: unknown): string => Array.isArray(value) ? `[${list(value, 4)}]` : isRecord(value) ? measure(value) : instruments.caption(value, { digits: 6, letters: 60 });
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

function swatches(p: Tools, shades: readonly unknown[], x: number, y: number, room: number, way = -1) {
  const wide = 20, pitch = wide + 3, some = shades.slice(0, Math.max(1, Math.min(8, Math.floor((room + 3) / pitch))));
  if (way < 0) x -= some.length * pitch - 3;
  some.forEach((shade, i) => isColor(shade) ? p.swatch(shade, x + i * pitch, y - 6, wide, 12) : p.text("—", x + i * pitch + wide / 2, y + 4, instruments.dim, 12, "middle"));
}

function share(name: string, words: string, room: number) {
  const wide = 13 * instruments.measure(name) + 12, rest = 12.5 * instruments.measure(words) + 4;
  return wide + rest <= room ? wide : Math.max(Math.min(wide, 0.45 * room), room - rest);
}

function drop({ config: { picks } }: { readonly config: { readonly picks: readonly Picked[] } }, port: string) {
  return { picks: picks.filter(pick => pick.port !== port) };
}

export default node({
  name: "Pick",
  types: {} as { data: { toggle: { path: Path; tint?: ReturnType<typeof tintAt> }; remove: string; enter: Path; scroll: number } },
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
  actions: {
    toggle(event) {
      const { config: { picks }, inputs: { data }, data: { path, tint } } = event, old = picks.find(pick => equalValues(pick.path, path));
      if (old) return drop(event, old.port);
      return { picks: [...picks, { port: portFor(path, picks.map(({ port }) => port)), path, ...typeAt(data, path, tint) }] };
    },
    remove: event => drop(event, event.data),
    enter: ({ data }) => ({ place: data, top: 0 }),
    leave({ inputs: { data }, config }) {
      const { place } = look(data, config.place);
      return { place: look(data, place.slice(0, -1)).place, top: 0 };
    },
    scroll: ({ start, dy, data: most }) => ({ top: Math.max(0, Math.min(most, Math.round(start.top + dy * (most + rows) / glass))) }),
  },
  display({ config: { picks, place, top: wanted }, ports, outputs }) {
    const { mint, amber, low, dim, red, ink } = instruments, { value: data, shape } = ports.data;
    const isPicked = (path: Path) => picks.some(pick => equalValues(pick.path, path)), toggled = (path: Path, tint: ReturnType<typeof tintAt>) => ui.action("toggle", { path, ...tint && { tint } });
    const seen = look(data, place), count = seen.steps?.length ?? seen.count ?? 0, most = Math.max(0, count - rows), top = Math.min(Math.floor(wanted), most);
    const shown = Array.from({ length: Math.min(rows, count) }, (_, i) => {
      const step = seen.steps ? seen.steps[top + i] : top + i, path = [...seen.path, step];
      const tint = tintAt(shape, path, data);
      return { step, path, tint, y: bar + 7 + i * pitch, picked: isPicked(path), ...preview(data, path, tint) };
    });
    const everything = isPicked([]), right = width - (most ? lane + 8 : 8), deep = seen.place.length > 0, whole = gather(data, seen.place, 1)[0];
    const paper = instruments.face(width, bed, p => {
      p.well(0, 0, width, bar);
      p.well(0, bar + 3, width, glass);
      if (deep) p.path("M17 9l-5 5 5 5", amber, 2.2);
      const size = data === null ? "" : measure(whole, seen.steps?.length), taken = Math.min(130, 13 * instruments.measure(size) + 4), room = width - taken - 48;
      if (data !== null && !deep) p.lamp(everything, 16, bar / 2, 4, amber);
      if (data !== null) p.text(deep ? route(seen.place, 13, room) : "Everything", 28, 18.5, everything && !deep ? "#ffffff" : low, 13, "start", room);
      p.text(size, width - 12, 18.5, mint, 13, "end", taken);
      p.note(!count && "—", { y: bar + 3 + glass / 2 });
      for (const { step, y, picked, words = "", number, inner, nested, shades } of shown) {
        const base = y + 15.5, end = right - (inner ? 16 : 2), name = String(step).slice(0, 80), part = share(name, words, end - 28);
        p.lamp(picked, 16, y + 11, 4, amber);
        p.text(name, 28, base, picked ? "#ffffff" : low, 13, "start", part - 8);
        if (shades) swatches(p, shades, end, y + pitch / 2, end - 28 - Math.min(part, 0.45 * end));
        else if (number !== undefined) p.number(number, { x: 28 + part, y: y + pitch / 2, width: end - 28 - part, size: 12.5 });
        else p.text(words, end, base, nested || words === "—" ? dim : mint, 12.5, "end", end - 28 - part);
        if (inner) p.path(`M${right - 9} ${y + 6.5}l4.5 4.5-4.5 4.5`, amber, 2);
      }
      if (most) p.rail(width - lane - 2, bar + 9, 8, glass - 12, rows / count, top / most);
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
    const key = (x: number, y: number, w: number, h: number, action: Press) => face.child(gp.div().absolute().left(x).top(y).size(w, h).rounded(3)
      .hover(look => look.bg("#ffffff17")).onPress(action));
    if (deep) key(4, 3, width - 100, bar - 6, ui.action("leave"));
    else if (data !== null) key(5, 3, width - 10, bar - 6, toggled([], tintAt(shape, [], data)));
    for (const { path, tint, y, inner, nested } of shown) {
      const toggle = toggled(path, tint), enter = ui.action("enter", path), split = nested ? 26 : inner ? right - 22 : right;
      key(5, y, split - 5, pitch, toggle);
      if (split < right) key(split, y, right - split, pitch, enter);
    }
    if (most) face.child(gp.div().absolute().left(width - lane - 6).top(bar + 3).size(lane + 6, glass).cursor("ns-resize").onDrag(ui.action("scroll", most), { follows: true }));
    const rack = picks.map(pick => {
      const wrong = data === null ? null : trouble(data, given(shape, pick)), value = outputs[pick.port], tint = tintAt(shape, pick.path, data);
      const plate = instruments.face(width, strip - 3, p => {
        p.well(0, 0, width, strip - 3);
        p.cross(16, strip / 2 - 1.5, low, 4);
        p.text(route(pick.path, 12, width - 48) || "Everything", 32, 17, low, 12, "start", width - 42);
        if (!wrong && value && tint && !tint.lists) return swatches(p, gather(data, pick.path, 9), 32, 29.5, width - 42, 1);
        if (!wrong && typeof value === "number") return p.number(value, { x: 32, y: 29.5, width: width - 42, align: "start", size: 14 });
        p.text(wrong ?? values(value), 32, 34.5, wrong ? red : value === null ? dim : mint, 14, "start", width - 42);
      });
      const row = gp.div().sizeFull().relative().child(plate.absolute().inset(0)).child(gp.div().absolute().left(4).top(3).size(24, strip - 9).rounded(3)
        .hover(look => look.bg("#ffffff17")).onPress(ui.action("remove", pick.port)));
      return instruments.mount(ui.fixed(width, strip, row), {}, { [pick.port]: (strip - 3) / 2 });
    });
    return [ui.column([
      instruments.mount(ui.fixed(width, bed, face), { data: bar + 3 + glass / 2 }),
      ...picks.length ? rack : [ui.fixed(width, 24, gp.row().sizeFull().justifyCenter().child(gp.text(data !== null ? "Click a value to give it a port" : "").fontSize(13).color(ink)))],
    ], { gap: "tight" })];
  },

  description: "Take values out of a record or a list of records",
  tags: ["column", "select", "field", "property", "key", "record", "json", "csv", "data", "extract", "get", "path", "attribute", "table"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 3.6h7M2 9h4.4M2 14.4h7"/><path d="M9.6 9h6.4m-2.6-2.6L16 9l-2.6 2.6" /><circle cx="8" cy="9" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#9bd3a6",
});
