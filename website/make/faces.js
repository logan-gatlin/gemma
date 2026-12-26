import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { Worker } from "node:worker_threads";
import { at, out } from "./kinds.js";

const engine = join(out, "engine/gemma.wasm"), facts = join(out, "engine/engine.json");
const known = new Map();
let worker, stamp, asked = 0;
const waiting = new Map();

function start() {
  worker = new Worker(at("website/make/face.js"));
  worker.unref();
  worker.on("message", ([number, answer]) => {
    waiting.get(number)(answer);
    waiting.delete(number);
    if (!waiting.size) worker.unref();
  });
}

export async function face(example) {
  if (!existsSync(engine)) return { problem: "The engine is not built yet: just website-engine" };
  const now = [engine, facts, ...["card.js", "plate.js", "floor.js", "engine/host.js", "engine/desk.js", "engine/trace.js", "engine/outside.js", "engine/script.js", "engine/sheet.js", "runs.js"].map(file => at("website/site/docs", file)), at("page/shims.ts"), at("page/stand.ts")].map(file => statSync(file).mtimeMs).join();
  if (now !== stamp) {
    worker?.terminate();
    known.clear();
    start();
    stamp = now;
  }
  const key = JSON.stringify(example);
  if (!known.has(key)) known.set(key, new Promise(done => {
    waiting.set(++asked, done);
    worker.ref();
    worker.postMessage([asked, example]);
  }));
  return known.get(key);
}

export const drawing = async () => existsSync(engine) && await face("driver") === true;
