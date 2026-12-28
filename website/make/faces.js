import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { Worker } from "node:worker_threads";
import { at, out, root } from "./kinds.js";

const engine = join(out, "engine/gemma.wasm"), store = at("target/website-faces");
const known = new Map(), waiting = new Map();
let worker, stamp, shelf, asked = 0;

const listed = (folder, wanted) => existsSync(folder) ? readdirSync(folder).filter(file => wanted.test(file)).sort().map(file => join(folder, file)) : [];
const drawn = () => [
  engine, ...listed(join(out, "engine"), /\.json$/),
  ...["face.js", "png.js", "width.js"].map(file => at("website/make", file)),
  ...["card.ts", "plate.ts", "floor.ts", "engine/host.ts", "engine/bridge.ts", "engine/desk.ts", "engine/trace.ts", "engine/sheet.ts", "engine/outside.ts", "engine/script.ts", "runs.ts"].map(file => at("website/site/docs", file)),
  at("page/shims.ts"), at("page/stand.ts"),
];
const sum = body => new Bun.CryptoHasher("sha256").update(body).digest("hex").slice(0, 24);

function start() {
  worker = new Worker(at("website/make/face.js"));
  worker.unref();
  worker.on("message", ([number, answer]) => {
    waiting.get(number)(answer);
    waiting.delete(number);
    if (!waiting.size) worker.unref();
  });
}

function draw(example) {
  if (!worker) start();
  return new Promise(done => {
    waiting.set(++asked, done);
    worker.ref();
    worker.postMessage([asked, example]);
  });
}

const failed = ({ problem, faults = {}, wrong = {}, cards }) => !!problem || Object.keys(faults).length > 0 || Object.values(wrong).some(ports => Object.keys(ports).length)
  || !!cards && (!Object.keys(cards).length || Object.values(cards).some(({ error }) => error));

async function kept(key, example) {
  const place = join(shelf, sum(key) + ".json");
  if (existsSync(place)) try { return JSON.parse(readFileSync(place, "utf8")); } catch {}
  const answer = await draw(example), body = JSON.stringify(answer);
  if (!failed(answer) && !body.includes("There is no graphics card") && !body.includes(root)) writeFileSync(place, body);
  return answer;
}

export async function face(example) {
  if (!existsSync(engine)) return { problem: "The engine is not built yet: just website-engine" };
  const files = drawn(), now = files.map(file => statSync(file).mtimeMs).join();
  if (now !== stamp) {
    worker?.terminate();
    worker = undefined;
    known.clear();
    const hash = new Bun.CryptoHasher("sha256");
    for (const file of files) hash.update(file).update(readFileSync(file));
    shelf = join(store, hash.digest("hex").slice(0, 24));
    mkdirSync(shelf, { recursive: true });
    for (const old of readdirSync(store).map(name => join(store, name)).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs).slice(6)) rmSync(old, { recursive: true, force: true });
    stamp = now;
  }
  const key = JSON.stringify(example);
  if (!known.has(key)) {
    const answer = example === "driver" || example.check ? draw(example) : kept(key, example);
    known.set(key, answer);
    answer.then(made => { if (failed(made) && known.get(key) === answer) known.delete(key); });
  }
  return known.get(key);
}

export const drawing = async () => existsSync(engine) && await face("driver") === true;
