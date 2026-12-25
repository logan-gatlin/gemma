import { readFileSync } from "node:fs";
import { freemem, totalmem } from "node:os";
import { join } from "node:path";
import { engine } from "../website/make/engine.js";
import { Desk } from "../website/site/docs/engine/desk.js";
import { host } from "../website/site/docs/engine/host.js";
import { folder } from "./pages.js";

const files = new Map(), CARD = "There is no graphics card here", ASSETS = "../docs/assets/";
engine(files);

function get(place, type) {
  const { text, from } = place.startsWith(ASSETS) ? { from: join(folder, "examples/assets", place.slice(ASSETS.length)) } : files.get("engine/" + place) ?? {};
  if (text === undefined && !from) return null;
  const bytes = text === undefined ? readFileSync(from) : Buffer.from(text);
  return type ? bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) : bytes.toString("utf8");
}

let calls;
async function call(name, ...given) {
  if (!calls) {
    const made = host({ get, memory: { freemem, totalmem }, webgpu: () => { throw new Error(CARD); }, width: text => 7 * text.length });
    await made.start(readFileSync(files.get("engine/gemma.wasm").from));
    ({ calls } = made);
  }
  return calls[name](...given);
}

export async function wrongIn({ at = 0.5, ...scene }) {
  const desk = new Desk(call, scene);
  if (!await desk.open()) return Object.values(desk.faults);
  desk.time = at;
  await desk.play(1000);
  for (let i = 0; desk.went.running && i < 40; i++) {
    await Bun.sleep(5);
    desk.time += 1 / 60;
    await desk.play(1000);
  }
  const found = desk.ids.map(id => desk.errors[id] ?? desk.displays[id]?.error).filter(error => error && !error.includes(CARD));
  await desk.close();
  return [...found, ...Object.values(desk.wrong).flatMap(ports => Object.values(ports))];
}
