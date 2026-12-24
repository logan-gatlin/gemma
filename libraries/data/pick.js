import { any, gp, instruments, ui } from "@gemma/core";
import { gather, isRecord, look, measure, pickFrom, shapeOf, trouble, typeAt, typeNames } from "./records.js";

const width = 280, bar = 28, pitch = 22, rows = 7, strip = 46, lane = 14;
const glass = 8 + rows * pitch, bed = bar + 3 + glass;

const same = (a, b) => a.length === b.length && a.every((step, i) => step === b[i]);
const isPath = path => Array.isArray(path) && path.every(step => step === true || typeof step === "string" || Number.isInteger(step) && step >= 0);
const nameOf = path => path.findLast(step => step !== true);
const holder = path => path.slice(0, path.lastIndexOf(nameOf(path))).findLast(step => typeof step === "string");

function portFor(path, taken) {
  const clean = step => String(step).replaceAll(".", " ").trim().slice(0, 60).toWellFormed();
  const name = clean(nameOf(path) ?? "value") || "value", above = holder(path);
  const plain = typeof nameOf(path) === "number" && above ? clean(above) + " " + name : name;
  const choices = [plain, ...above ? [clean(above) + " " + name] : []];
  for (let n = 1; ; n++) {
    const free = choices.find(name => !taken.includes(name));
    if (free) return free;
    choices.push(plain + " " + n);
  }
}

function route(path, size, room) {
  const names = path.filter(step => step !== true).map(String), parts = names.map(name => name.length > 36 ? name.slice(0, 35).toWellFormed() + "…" : name);
  let from = 0;
  const written = () => (from ? "… › " : "") + parts.slice(from).join(" › ");
  while (from < parts.length - 1 && instruments.measure(written()) * size > room) from++;
  return written();
}

const brief = value => Array.isArray(value) ? `[${list(value, 4)}]` : isRecord(value) ? measure(value) : instruments.caption(value, { digits: 6, letters: 60 });
const list = (items, most = 8) => items.slice(0, most).map(brief).join(", ") + (items.length > most ? ", …" : "");
const values = value => Array.isArray(value) && value.length ? list(value) : Array.isArray(value) ? "Empty" : brief(value);

function preview(data, path) {
  const found = gather(data, path, 9), first = found.find(value => value !== null && value !== undefined);
  if (first === undefined) return { words: "—" };
  const inner = typeof first === "object", nested = isRecord(first) || inner && (!first.length || first.some(item => item !== null && typeof item === "object"));
  return { inner, nested, words: nested ? measure(first) : list(inner ? first : found) };
}

function share(name, words, room) {
  const wide = 13 * instruments.measure(name) + 12, rest = 12.5 * instruments.measure(words) + 4;
  return wide + rest <= room ? wide : Math.max(Math.min(wide, 0.45 * room), room - rest);
}

function drop({ config: { picks }, used }, port) {
  if (used.includes(port)) throw `Pick would lose ${port}, which has a cable. Unplug it first.`;
  return { picks: picks.filter(pick => pick.port !== port) };
}

export default {
  name: "Pick",
  config: { picks: [], place: [], top: 0 },
  validate({ config: { picks, place, top } }) {
    if (!isPath(place) || !(Number.isInteger(top) && top >= 0)) throw "The place in the data is no path.";
    if (!Array.isArray(picks) || !picks.every(({ port, path, type, lists }) => typeof port === "string" && port && !port.includes(".") &&
      isPath(path) && typeNames.includes(type) && Number.isInteger(lists) && lists >= 0 && lists < 16)) throw "A picked value needs a port, a path and a type.";
    if (new Set(picks.map(({ port }) => port)).size < picks.length) throw "Two picked values have the same port.";
  },
  inputs: { data: any() },
  outputs: ({ config, shapes }) => Object.fromEntries(config.picks.map(pick => [pick.port, shapeOf(shapes.data, pick)])),
  labels: ({ config }) => ({ outputs: Object.fromEntries(config.picks.map(({ port }) => [port, port])) }),
  execute: ({ config, inputs: { data } }) => Object.fromEntries(config.picks.map(pick => [pick.port, pickFrom(data, pick)])),
  actions: {
    toggle(event) {
      const { config: { picks }, inputs: { data }, data: path } = event, old = picks.find(pick => same(pick.path, path));
      if (old) return drop(event, old.port);
      return { picks: [...picks, { port: portFor(path, picks.map(({ port }) => port)), path, ...typeAt(data, path) }] };
    },
    remove: event => drop(event, event.data),
    enter: ({ data }) => ({ place: data, top: 0 }),
    leave({ inputs: { data }, config }) {
      const { place } = look(data, config.place);
      return { place: look(data, place.slice(0, -1)).place, top: 0 };
    },
    scroll: ({ start, dy, data: most }) => ({ top: Math.max(0, Math.min(most, Math.round(start.top + dy * (most + rows)))) }),
  },
  display({ config: { picks, place, top: wanted }, ports, output }) {
    const { mint, amber, low, dim, red, ink } = instruments, data = ports.data.value;
    const seen = look(data, place), count = seen.steps?.length ?? seen.count ?? 0, most = Math.max(0, count - rows), top = Math.min(wanted, most);
    const shown = Array.from({ length: Math.min(rows, count) }, (_, i) => {
      const step = seen.steps ? seen.steps[top + i] : top + i, path = [...seen.path, step];
      return { step, path, y: bar + 7 + i * pitch, picked: picks.some(pick => same(pick.path, path)), ...preview(data, path) };
    });
    const right = width - (most ? lane + 8 : 8), deep = seen.place.length > 0, whole = gather(data, seen.place, 1)[0];
    const paper = instruments.face(width, bed, p => {
      p.well(0, 0, width, bar);
      p.well(0, bar + 3, width, glass);
      if (deep) p.path("M17 9l-5 5 5 5", amber, 2.2);
      const size = data === null ? "" : measure(whole), taken = Math.min(130, 13 * instruments.measure(size) + 4), room = width - taken - (deep ? 48 : 32);
      p.text(deep ? 28 : 12, 18.5, deep ? route(seen.place, 13, room) : data === null ? "No data" : "Everything", data === null ? dim : low, 13, "start", room);
      p.text(width - 12, 18.5, size, data === null ? dim : mint, 13, "end", taken);
      if (data !== null && !count) p.text(width / 2, bar + 3 + glass / 2 + 5, seen.alone === undefined || seen.alone === null ? "Empty" : "Nothing in here to pick from", dim, 13, "middle", width - 20);
      for (const { step, y, picked, words, inner, nested } of shown) {
        const base = y + 15.5, end = right - (inner ? 16 : 2), name = String(step).slice(0, 80), part = share(name, words, end - 28);
        p.lamp(16, y + 11, picked, 4, amber);
        p.text(28, base, name, picked ? "#ffffff" : low, 13, "start", part - 8);
        p.text(end, base, words, nested || words === "—" ? dim : mint, 12.5, "end", end - 28 - part);
        if (inner) p.path(`M${right - 9} ${y + 6.5}l4.5 4.5-4.5 4.5`, amber, 2);
      }
      if (most) {
        const length = glass - 12, thumb = Math.max(18, length * rows / count);
        p.draw.rect(width - lane - 2, bar + 9, 8, length, { radius: 4, fill: "#0b1416" });
        p.draw.rect(width - lane - 1, bar + 9 + (length - thumb) * top / most, 6, thumb, { radius: 3, fill: "#8fa3a6" });
      }
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
    const key = (x, y, w, h, action) => face.child(gp.div().absolute().left(x).top(y).size(w, h).rounded(3)
      .hover({ bg: "#ffffff17" }).cursor("pointer").onPress(action));
    if (deep) key(4, 3, width - 100, bar - 6, ui.action("leave"));
    for (const { path, y, inner, nested } of shown) {
      const toggle = ui.action("toggle", path), enter = ui.action("enter", path), split = nested ? 26 : inner ? right - 22 : right;
      key(5, y, split - 5, pitch, toggle);
      if (split < right) key(split, y, right - split, pitch, enter);
    }
    if (most) face.child(gp.div().absolute().left(width - lane - 6).top(bar + 3).size(lane + 6, glass).cursor("ns-resize").onDrag(ui.action("scroll", most)));
    const rack = picks.map(pick => {
      const wrong = data === null ? null : trouble(data, pick), value = output(pick.port);
      const plate = instruments.face(width, strip - 3, p => {
        p.well(0, 0, width, strip - 3);
        p.path(`M12 ${strip / 2 - 5.5}l8 8M20 ${strip / 2 - 5.5}l-8 8`, low, 1.8);
        p.text(32, 17, route(pick.path, 12, width - 48), low, 12, "start", width - 42);
        p.text(32, 34.5, wrong ?? values(value), wrong ? red : value === null ? dim : mint, 14, "start", width - 42);
      });
      const row = gp.div().sizeFull().relative().child(plate.absolute().inset(0)).child(gp.div().absolute().left(4).top(3).size(24, strip - 9).rounded(3)
        .hover({ bg: "#ffffff17" }).cursor("pointer").onPress(ui.action("remove", pick.port)));
      return instruments.mount(ui.fixed(width, strip, row), {}, { [pick.port]: (strip - 3) / 2 });
    });
    return [ui.column([
      instruments.mount(ui.fixed(width, bed, face), { data: bar + 3 + glass / 2 }),
      ...picks.length ? rack : [ui.fixed(width, 24, gp.row().sizeFull().justifyCenter().child(gp.text(count ? "Click a value to give it a port" : "").fontSize(13).color(ink)))],
    ], { gap: "tight" })];
  },

  description: "Take values out of a record or a list of records",
  tags: ["field", "column", "property", "key", "record", "json", "csv", "data", "select", "extract", "get", "path", "attribute"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 3.6h7M2 9h4.4M2 14.4h7"/><path d="M9.6 9h6.4m-2.6-2.6L16 9l-2.6 2.6" /><circle cx="8" cy="9" r="1" fill="currentColor"/>
  </svg>`,
  accent: "#9bd3a6",
};
