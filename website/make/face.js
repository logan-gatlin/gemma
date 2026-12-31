import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { freemem, totalmem } from "node:os";
import { join } from "node:path";
import { createRequire } from "node:module";
import { parentPort } from "node:worker_threads";
import { drawingOf, html } from "../site/docs/card.js";
import { Desk } from "../site/docs/engine/desk.js";
import { arranged, cabled, frame, nested, stacked } from "../site/docs/floor.js";
import { host } from "../site/docs/engine/host.js";
import { at, out } from "./kinds.js";
import { png } from "./png.js";
import { widths } from "./width.js";

const base = join(out, "engine") + "/", bold = widths(at("website/site/fonts/noto-bold.woff2")), plain = widths(at("website/site/docs/fonts/adwaita.woff2")), code = widths(at("website/site/fonts/cascadia.woff2"));
const measure = (text, size, heavy) => plain(text, size) * (heavy ? 1.05 : 1);
const get = (place, type) => {
  try {
    const bytes = readFileSync(base + place);
    return type ? bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) : bytes.toString("utf8");
  } catch { return null; }
};
const card = await import(createRequire(at("libraries/graphics/pass-worker.ts")).resolve("webgpu")).catch(() => null);
const { calls, start } = host({ get, memory: { freemem, totalmem }, webgpu: () => { if (!card) throw new Error("There is no graphics card here"); return card; }, width: (text, size, weight, family) => [text => measure(text, size, weight > 500), bold, code][family](text, size) });
const ready = start(readFileSync(base + "gemma.wasm"));
const PATIENCE = 5 * 60_000;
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
async function draw({ source, nodes, cables = [], files, signatures, time = 0, positions, groups = [], graphOnly }) {
  const desk = new Desk(call, { source, nodes, cables, files, signatures, groups });
  try {
    if (!await desk.open()) return { faults: desk.faults };
    if (Object.keys(desk.wrong).length || graphOnly) return { wrong: desk.wrong };
    return await render(desk, nodes, cables, positions, time);
  } finally { await desk.close(); }
}

async function render(desk, nodes, cables, positions, time) {
  const end = performance.now() + PATIENCE, making = () => desk.late || desk.went.pending || Object.values(desk.displays).some(display => display.busy);
  const play = async limit => {
    await desk.play(limit);
    while (making() && performance.now() < end) {
      await Bun.sleep(25);
      await desk.play();
    }
  };
  const faultOf = id => desk.errors[id] ?? desk.displays[id]?.error ?? desk.displays[id]?.media_error ?? desk.displays[id]?.code_error?.message;
  desk.time = time;
  await play(1000);
  const blank = () => desk.ids.filter(id => !desk.layouts[id] && !faultOf(id));
  for (let i = 0; i < 400 && !making() && (blank().length || desk.went.running && (i < 60 || desk.ids.some(faultOf))); i++) {
    await Bun.sleep(25);
    desk.time += 1 / 60;
    await play();
  }
  for (const { id } of nodes) {
    const fault = faultOf(id);
    if (fault) return { problem: `${id}: ${fault.message ?? fault}` };
  }
  if (making()) return { problem: `No finished picture after ${PATIENCE / 60_000} minutes` };
  if (blank().length) return { problem: `No face after ten seconds: ${blank().join(", ")}` };
  cap ??= calls.cap();
  const pictures = {}, stills = print => {
    const name = `${createHash("sha256").update(print.bytes).digest("hex").slice(0, 16)}.png`;
    pictures[name] ??= png(print).toString("base64");
    return "prints/" + name;
  };
  const { ids, groups, cables: links } = desk.surface, several = ids.length > 1, sizes = Object.fromEntries(ids.map(id => [id, desk.layouts[id].size]));
  const terminals = (group, window) => calls.terminals(desk.interfaces[group.id], group.name, window);
  const { places, size, layouts = {} } = groups.length ? nested(arranged, ids, links, sizes, groups, terminals) : positions && ids.every(id => positions[id]) ? spread(Object.fromEntries(ids.map(id => [id, positions[id]])), sizes) : several ? arranged(ids, links, sizes) : { places: { [ids[0]]: [0, 0] }, size: desk.layouts[ids[0]]?.size };
  const narrow = several ? nested(stacked, ids, links, sizes, groups, terminals) : { places, size, first: size?.[0] }, cards = {};
  const [far, close] = [{ places, layouts }, narrow].map(({ places, layouts }) => cabled(lead, cables, places, { ...desk.layouts, ...layouts }));
  const { wires } = far, paths = ({ cables, raised }) => ({ behind: cables.map(html).join(""), raised: raised.map(html).join("") });
  const frames = groups.map(group => ({ id: group.id, places: [places, narrow.places].map(at => at[group.id]), sizes: [layouts, narrow.layouts].map(at => at[group.id].size), html: html(frame(group, layouts, wires, cap)) }));
  const draw = drawingOf(desk, { measure, cap, stills }, wires);
  for (const id of ids) {
    const layout = desk.layouts[id];
    cards[id] = { size: layout.size, place: places[id], close: narrow.places[id], title: layout.whole, html: html(draw(id)) };
  }
  const told = { cards, frames, layouts, pictures, size, narrow, far: paths(far), close: paths(close), facts: Object.fromEntries(Object.entries(desk.facts).map(([kind, { name, description }]) => [kind, { name, description }])), wrong: desk.wrong, interfaces: desk.interfaces };
  return told;
}

process.on("unhandledRejection", () => {});
const short = { driver: draws, fittings: () => calls.fittings() };
let queue = ready;
parentPort.on("message", ([number, example]) => {
  queue = queue.then(() => (short[example] ?? draw)(example)).catch(error => ({ problem: error?.message ?? String(error) })).then(answer => parentPort.postMessage([number, JSON.parse(JSON.stringify(answer))]));
});
