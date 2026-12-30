import { closeSync, existsSync, fstatSync, openSync, readdirSync, readSync, statSync } from "node:fs";
import { join } from "node:path";

const [, , heard, project, patience, ...pictured] = process.argv;
const placed = await Bun.file(join(project, "workspace.json")).json(), nodes = Object.entries(placed.nodes).filter(([, { kind }]) => kind), kinds = new Set(nodes.map(([, { kind }]) => kind)), engines = new Map();

function fresh(file, from) {
  const opened = openSync(file, "r"), bytes = Buffer.alloc(fstatSync(opened).size - from);
  readSync(opened, bytes, 0, bytes.length, from);
  closeSync(opened);
  return bytes.subarray(0, bytes.lastIndexOf(10) + 1);
}

function listen(name) {
  const file = join(heard, name);
  if (!engines.has(name)) engines.set(name, { name, read: 0, faces: new Map(), errors: new Map(), verdicts: new Map(), parts: new Map(), prints: new Map(), sizes: [] });
  const engine = engines.get(name), bytes = fresh(file, engine.read);
  engine.read += bytes.length;
  engine.wrote = statSync(file).mtimeMs;
  for (const line of bytes.toString().split("\n")) {
    if (line[0] === "x") engine.over = true;
    if (line[0] === "m") engine.sizes.push(JSON.parse(line.slice(1))[1]);
    if (!"jebf".includes(line[0] ?? " ")) continue;
    const sizes = engine.sizes.splice(0);
    if (!line.startsWith("j{")) continue;
    const told = JSON.parse(line.slice(1)), { errors, cards } = told;
    if (!cards?.displays || !errors) {
      for (const kind of Object.keys(told)) if (kinds.has(kind) && told[kind]) engine.verdicts.set(kind, told[kind].error);
      continue;
    }
    engine.errors = new Map(Object.entries(errors));
    engine.waiting = new Set(cards.waits ? cards.again : []);
    for (const [id, face] of Object.entries(cards.displays)) engine.faces.set(id, face);
    for (const [part, face] of cards.parts) engine.parts.set(part, face);
    cards.prints.forEach((print, i) => engine.prints.set(print, sizes[i]));
    for (const part of cards.dropped) for (const kept of [engine.parts, engine.prints]) kept.delete(part);
  }
  return engine;
}

function read(engine, part) {
  const base = Array.isArray(part) ? part[0] : part;
  return typeof base === "number" ? engine.parts.get(base) : base;
}

function shows(engine, part) {
  const { image, children = [] } = read(engine, part) ?? {};
  return engine.prints.get(read(engine, image)?.pixels) > 0 || children.some(child => shows(engine, child));
}

function troubles() {
  const all = readdirSync(heard).map(listen).sort((a, b) => b.wrote - a.wrote), living = all.filter(engine => !engine.over && existsSync("/proc/" + engine.name));
  return nodes.flatMap(([id, { kind }]) => {
    const engine = living.find(engine => engine.faces.has(id) || engine.errors.has(id));
    const face = engine?.faces.get(id), card = face?.card, refused = all.find(engine => engine.verdicts.has(kind))?.verdicts.get(kind);
    const fault = refused ?? engine?.errors.get(id) ?? face?.error ?? face?.media_error ?? face?.code_error?.message;
    if (fault != null) return `The card ${id}: ${fault}`;
    if (!card || !read(engine, card.root) || (card.face != null && !read(engine, card.face))) return `The card ${id}: it is not drawn`;
    if (pictured.includes(id) && !shows(engine, card.face ?? card.root)) return `The card ${id}: ${engine.waiting.has(id) ? "it still waits for its picture" : "it shows no picture"}`;
    return [];
  });
}

const end = performance.now() + 1000 * patience;
let left = troubles();
while (left.length && performance.now() < end) {
  await Bun.sleep(500);
  left = troubles();
}
for (const trouble of left) console.log(trouble);
process.exit(left.length ? 1 : 0);
