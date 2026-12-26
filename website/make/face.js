import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { freemem, totalmem } from "node:os";
import { join } from "node:path";
import { createRequire } from "node:module";
import { parentPort } from "node:worker_threads";
import { html, painter } from "../site/docs/card.js";
import { Desk } from "../site/docs/engine/desk.js";
import { arranged, cabled, frame, nested, stacked } from "../site/docs/floor.js";
import { host } from "../site/docs/engine/host.js";
import { matched, shapes, tried, walked } from "../site/docs/runs.js";
import { at, out, source } from "./kinds.js";
import { png } from "./png.js";
import { widths } from "./width.js";

const ASSETS = "../docs/assets/", base = join(out, "engine") + "/", bold = widths(at("website/site/fonts/noto-bold.woff2")), plain = widths(at("website/site/docs/fonts/adwaita.woff2")), code = widths(at("website/site/fonts/cascadia.woff2"));
const measure = (text, size, heavy) => plain(text, size) * (heavy ? 1.05 : 1);
const get = (place, type) => {
  try {
    const bytes = readFileSync(place.startsWith(ASSETS) ? join(source(), "examples", "assets", place.slice(ASSETS.length)) : base + place);
    return type ? bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) : bytes.toString("utf8");
  } catch { return null; }
};
const card = await import(createRequire(at("libraries/graphics/pass-worker.ts")).resolve("webgpu")).catch(() => null);
const { calls, start } = host({ get, memory: { freemem, totalmem }, webgpu: () => { if (!card) throw new Error("There is no graphics card here"); return card; }, width: (text, size, weight, family) => [text => measure(text, size, weight > 500), bold, code][family](text, size) });
const ready = start(readFileSync(base + "gemma.wasm"));
let cap;

const lead = given => calls.lead(given);

function spread(at, sizes) {
  const least = [0, 1].map(way => Math.min(...Object.values(at).map(place => place[way]))), places = Object.fromEntries(Object.entries(at).map(([id, place]) => [id, place.map((n, way) => n - least[way])]));
  return { places, size: [0, 1].map(way => Math.max(...Object.entries(places).map(([id, place]) => place[way] + sizes[id][way]))) };
}

async function draws() {
  try {
    return !!await card.create([]).requestAdapter();
  } catch { return false; }
}

const call = async (name, ...given) => calls[name](...given);
async function draw({ nodes, cables = [], files, time = 0, pairs, tries, rows, leads, positions, groups = [], panel, across }) {
  if (leads) return leads.map(given => calls.lead(given));
  if (tries) return tried(call, tries.kind, tries.source, tries.given);
  if (pairs) {
    const found = await shapes(call, pairs.flat());
    return Promise.all(pairs.map((_, i) => matched(call, found[2 * i], found[2 * i + 1])));
  }
  const desk = new Desk(call, { nodes, cables, files, groups, panel });
  if (!await desk.open()) return { faults: desk.faults };
  desk.time = time;
  const notes = rows && await walked(call, desk, rows);
  if (!rows) await desk.play(1000);
  for (let i = 0; !rows && i < 60 && (desk.went.running || desk.outside.live && i < 4); i++) {
    await Bun.sleep(25);
    desk.time += 1 / 60;
    await desk.play();
  }
  cap ??= calls.cap();
  const pictures = {}, stills = print => {
    const name = `${createHash("sha256").update(print.bytes).digest("hex").slice(0, 16)}.png`;
    pictures[name] ??= png(print).toString("base64");
    return "prints/" + name;
  };
  if (panel) {
    const drawn = async () => {
      const paint = painter({ measure, cap, parts: desk.parts, prints: desk.prints, stills });
      return html(paint.panel(desk.panelView, desk));
    };
    const far = await drawn();
    await desk.mount(panel, across);
    await desk.play();
    const told = { far, close: await drawn(), pictures, strange: desk.strange };
    await desk.close();
    return told;
  }
  const ids = nodes.map(({ id }) => id).filter(id => desk.layouts[id]), several = ids.length > 1, sizes = Object.fromEntries(ids.map(id => [id, desk.layouts[id].size]));
  const terminals = (group, window) => calls.terminals(desk.interfaces[group.id], group.name, window);
  const { places, size, layouts = {} } = groups.length ? nested(arranged, ids, cables, sizes, groups, terminals) : positions && ids.every(id => positions[id]) ? spread(Object.fromEntries(ids.map(id => [id, positions[id]])), sizes) : several ? arranged(ids, cables, sizes) : { places: { [ids[0]]: [0, 0] }, size: desk.layouts[ids[0]]?.size };
  const narrow = several ? nested(stacked, ids, cables, sizes, groups, terminals) : { places, size, first: size?.[0] }, [{ wires, cables: drawn }, { cables: close }] = [{ places, layouts }, narrow].map(({ places, layouts }) => cabled(lead, cables, places, { ...desk.layouts, ...layouts })), cards = {};
  const frames = groups.map(group => ({ id: group.id, places: [places, narrow.places].map(at => at[group.id]), sizes: [layouts, narrow.layouts].map(at => at[group.id].size), html: html(frame(group, layouts, wires)) }));
  for (const id of ids) {
    const { kind, config, given } = desk.node(id), display = desk.displays[id], layout = desk.layouts[id], error = desk.errors[id] ?? display?.error;
    const plugged = { ...Object.fromEntries(Object.keys(given).map(port => [">" + port, [0]])), ...wires[id] };
    const paint = painter({ measure, cap, parts: desk.parts, prints: desk.prints, stills });
    cards[id] = { size: layout.size, place: places[id], close: narrow.places[id], title: layout.whole, error, html: html(paint({ id, layout, display, facts: desk.facts[kind], wires: plugged, fault: error, sign: desk.sign(id), held: { config: { ...desk.interfaces[id].config, ...config } } })) };
  }
  const told = { cards, frames, layouts, pictures, size, notes, narrow, cables: drawn.map(html).join(""), close: close.map(html).join(""), facts: Object.fromEntries(Object.entries(desk.facts).map(([kind, { name, description }]) => [kind, { name, description }])), wrong: desk.wrong, strange: desk.strange, interfaces: desk.interfaces };
  await desk.close();
  return told;
}

process.on("unhandledRejection", () => {});
const short = { driver: draws, fittings: () => calls.fittings() };
let queue = ready;
parentPort.on("message", ([number, example]) => {
  queue = queue.then(() => (short[example] ?? draw)(example)).catch(error => ({ problem: error?.message ?? String(error) })).then(answer => parentPort.postMessage([number, JSON.parse(JSON.stringify(answer))]));
});
