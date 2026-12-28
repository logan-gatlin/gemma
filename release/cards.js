import { closeSync, fstatSync, openSync, readdirSync, readSync, statSync } from "node:fs";
import { join } from "node:path";

const [, , heard, project, patience, ...pictured] = process.argv;
const { nodes } = await Bun.file(join(project, "workspace.json")).json(), kinds = new Set(Object.values(nodes).map(({ kind }) => kind)), engines = new Map();

function fresh(file, from) {
  const opened = openSync(file, "r"), bytes = Buffer.alloc(fstatSync(opened).size - from);
  readSync(opened, bytes, 0, bytes.length, from);
  closeSync(opened);
  return bytes.subarray(0, bytes.lastIndexOf(10) + 1);
}

function listen(name) {
  const file = join(heard, name);
  if (!engines.has(name)) engines.set(name, { read: 0, wrote: 0, rows: {}, faces: {}, errors: {}, verdicts: {}, parts: new Map() });
  const engine = engines.get(name), bytes = fresh(file, engine.read);
  engine.read += bytes.length;
  engine.wrote = statSync(file).mtimeMs;
  for (const line of bytes.toString().split("\n")) {
    const [, first] = /^j\{"([^"]+)":/.exec(line) ?? [];
    if (!["rows", "hands"].includes(first) && !kinds.has(first)) continue;
    const told = JSON.parse(line.slice(1)), { rows = [], errors, displays, parts = [] } = told;
    for (const kind of kinds) if (told[kind]) engine.verdicts[kind] = told[kind];
    for (const [id, row] of rows) engine.rows[id] = row;
    if (errors) engine.errors = errors;
    for (const [part, face] of parts) engine.parts.set(part, face);
    Object.assign(engine.faces, displays);
  }
}

function shows(parts, part) {
  const read = part => typeof part === "number" ? parts.get(part) : part, { image, children = [] } = read(part) ?? {};
  return read(image)?.pixels != null || children.some(child => shows(parts, child));
}

function troubles() {
  for (const name of readdirSync(heard)) listen(name);
  const all = [...engines.values()].sort((a, b) => b.wrote - a.wrote);
  return Object.entries(nodes).flatMap(([id, { kind }]) => {
    const runs = all.find(({ rows }) => rows[id]), draws = all.find(({ faces }) => faces[id]), face = draws?.faces[id];
    const [, , , , , , error, waits] = runs?.rows[id] ?? [], refused = all.find(({ verdicts }) => verdicts[kind])?.verdicts[kind].error;
    const said = refused ?? runs?.errors[id] ?? error ?? face?.error ?? face?.media_error;
    const trouble = said ?? (!runs || !face?.card ? "it is not drawn"
      : pictured.includes(id) && !shows(draws.parts, face.card.face ?? face.card.root) ? waits ? "it still waits for its picture" : "it shows no picture" : null);
    return trouble === null ? [] : `The card ${id}: ${trouble}`;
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
