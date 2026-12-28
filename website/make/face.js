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
async function draw({ source, nodes, cables = [], files, time = 0, positions, groups = [], shader }) {
  const desk = new Desk(call, { source, nodes, cables, files, groups });
  try {
    if (!await desk.open()) return { faults: desk.faults };
    if (shader) {
      const verdict = await calls.check(desk.stage, nodes[0].id, "source", nodes[0].config.source, PATIENCE);
      if (verdict === "late") return { problem: `The shader is not checked after ${PATIENCE / 60_000} minutes` };
      if (verdict?.message) return { problem: verdict.message };
    }
    return await render(desk, nodes, cables, groups, positions, time);
  } finally { await desk.close(); }
}

async function render(desk, nodes, cables, groups, positions, time) {
  const end = performance.now() + PATIENCE, making = () => desk.late || desk.went.pending;
  const play = async limit => {
    await desk.play(limit);
    while (making() && performance.now() < end) {
      await Bun.sleep(25);
      await desk.play();
    }
  };
  const faultOf = id => desk.errors[id] ?? desk.displays[id]?.error ?? desk.displays[id]?.media_error;
  desk.time = time;
  await play(1000);
  const blank = () => nodes.map(({ id }) => id).filter(id => !desk.layouts[id] && !faultOf(id));
  for (let i = 0; i < 400 && !making() && (blank().length || desk.went.running && (i < 60 || nodes.some(({ id }) => faultOf(id)))); i++) {
    await Bun.sleep(25);
    desk.time += 1 / 60;
    await play();
  }
  if (making()) return { problem: [`No finished picture after ${PATIENCE / 60_000} minutes`, ...new Set(nodes.map(({ id }) => faultOf(id)).filter(Boolean))].join(": ") };
  if (blank().length) {
    const problem = `No face after ten seconds: ${blank().join(", ")}`;
    return { problem };
  }
  cap ??= calls.cap();
  const pictures = {}, stills = print => {
    const name = `${createHash("sha256").update(print.bytes).digest("hex").slice(0, 16)}.png`;
    pictures[name] ??= png(print).toString("base64");
    return "prints/" + name;
  };
  const ids = nodes.map(({ id }) => id).filter(id => desk.layouts[id]), several = ids.length > 1, sizes = Object.fromEntries(ids.map(id => [id, desk.layouts[id].size]));
  const terminals = (group, window) => calls.terminals(desk.interfaces[group.id], group.name, window);
  const { places, size, layouts = {} } = groups.length ? nested(arranged, ids, cables, sizes, groups, terminals) : positions && ids.every(id => positions[id]) ? spread(Object.fromEntries(ids.map(id => [id, positions[id]])), sizes) : several ? arranged(ids, cables, sizes) : { places: { [ids[0]]: [0, 0] }, size: desk.layouts[ids[0]]?.size };
  const narrow = several ? nested(stacked, ids, cables, sizes, groups, terminals) : { places, size, first: size?.[0] }, [{ wires, cables: drawn }, { cables: close }] = [{ places, layouts }, narrow].map(({ places, layouts }) => cabled(lead, cables, places, { ...desk.layouts, ...layouts })), cards = {};
  const frames = groups.map(group => ({ id: group.id, places: [places, narrow.places].map(at => at[group.id]), sizes: [layouts, narrow.layouts].map(at => at[group.id].size), html: html(frame(group, layouts, wires)) }));
  for (const id of ids) {
    const { kind, config, given } = desk.node(id), display = desk.displays[id], layout = desk.layouts[id], error = faultOf(id);
    const plugged = { ...Object.fromEntries(Object.keys(given).map(port => [">" + port, [0]])), ...wires[id] };
    const paint = painter({ measure, cap, parts: desk.parts, prints: desk.prints, stills });
    cards[id] = { size: layout.size, place: places[id], close: narrow.places[id], title: layout.whole, error, html: html(paint({ id, layout, display, facts: desk.facts[kind], wires: plugged, fault: error, sign: desk.sign(id), held: { config: { ...desk.interfaces[id].config, ...config } } })) };
  }
  const told = { cards, frames, layouts, pictures, size, narrow, cables: drawn.map(html).join(""), close: close.map(html).join(""), facts: Object.fromEntries(Object.entries(desk.facts).map(([kind, { name, description }]) => [kind, { name, description }])), wrong: desk.wrong, interfaces: desk.interfaces };
  return told;
}

process.on("unhandledRejection", () => {});
const short = { driver: draws, fittings: () => calls.fittings() };
let queue = ready;
parentPort.on("message", ([number, example]) => {
  queue = queue.then(() => (short[example] ?? draw)(example)).catch(error => ({ problem: error?.message ?? String(error) })).then(answer => parentPort.postMessage([number, JSON.parse(JSON.stringify(answer))]));
});
