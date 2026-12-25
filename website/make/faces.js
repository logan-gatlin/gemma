import { existsSync, statSync } from "node:fs";
import { Worker } from "node:worker_threads";
import { at } from "./kinds.js";

const engine = at("target/website/engine/gemma.wasm");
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
  const now = ["target/website/engine/gemma.wasm", "target/website/engine/engine.json", ...["card.js", "floor.js", "engine/host.js", "engine/desk.js", "engine/trace.js", "engine/shims.js", "engine/outside.js", "engine/script.js", "runs.js"].map(file => "website/site/docs/" + file)].map(file => statSync(at(file)).mtimeMs).join();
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
