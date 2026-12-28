import { closeSync, existsSync, fstatSync, openSync, readdirSync, readSync, statSync } from "node:fs";
import { join } from "node:path";

const [, , heard, project, patience, ...pictured] = process.argv;
const placed = await Bun.file(join(project, "workspace.json")).json(), nodes = Object.entries(placed.nodes).filter(([, { kind }]) => kind), kinds = new Set(nodes.map(([, { kind }]) => kind)), engines = new Map(), media = new Map();
let turn = 0;

function fresh(file, from) {
  const opened = openSync(file, "r"), bytes = Buffer.alloc(fstatSync(opened).size - from);
  readSync(opened, bytes, 0, bytes.length, from);
  closeSync(opened);
  return bytes.subarray(0, bytes.lastIndexOf(10) + 1);
}

function listen(name) {
  const file = join(heard, name);
  if (!engines.has(name)) engines.set(name, { read: 0, wrote: 0, rows: {}, faces: {}, errors: {}, verdicts: {}, parts: new Map(), prints: new Map(), sizes: [], over: false });
  const engine = engines.get(name), bytes = fresh(file, engine.read);
  engine.read += bytes.length;
  engine.wrote = statSync(file).mtimeMs;
  for (const line of bytes.toString().split("\n")) {
    if (line[0] === "x") engine.over = true;
    if (line[0] === "m") engine.sizes.push(JSON.parse(line.slice(1))[1]);
    if (!"jebf".includes(line[0] ?? " ")) continue;
    const sizes = engine.sizes.splice(0), [, first] = /^j\{"([^"]+)":/.exec(line) ?? [];
    if (!["rows", "again"].includes(first) && !kinds.has(first)) continue;
    const told = JSON.parse(line.slice(1)), { rows = [], errors, displays = {}, parts = [], prints = [], dropped = [], media: lent = [], blocks = [] } = told;
    turn++;
    for (const kind of kinds) if (told[kind]) engine.verdicts[kind] = told[kind];
    for (const [id, row] of rows) engine.rows[id] = { turn, row };
    if (errors) engine.errors = errors;
    for (const [part, face] of parts) engine.parts.set(part, face);
    lent.forEach(([number], i) => {
      const own = sizes.splice(0, blocks[i][0]);
      media.set(number, own.length > 0 && own.every(size => size > 0));
    });
    for (const [print, number] of prints) engine.prints.set(print, number ?? sizes.shift() > 0);
    for (const part of dropped) for (const kept of [engine.parts, engine.prints]) kept.delete(part);
    for (const id in displays) engine.faces[id] = { turn, face: displays[id] };
  }
}

function shows(engine, part) {
  const read = part => typeof part === "number" ? engine.parts.get(part) : part, { image, children = [] } = read(part) ?? {};
  const print = engine.prints.get(read(image)?.pixels);
  return print === true || media.get(print) === true || children.some(child => shows(engine, child));
}

const newest = (engines, side, id) => engines.filter(engine => engine[side][id]).sort((a, b) => b[side][id].turn - a[side][id].turn)[0];

function troubles() {
  for (const name of readdirSync(heard)) listen(name);
  const all = [...engines.values()].sort((a, b) => b.wrote - a.wrote), living = [...engines].filter(([name, { over }]) => !over && existsSync("/proc/" + name)).map(([, engine]) => engine);
  return nodes.flatMap(([id, { kind }]) => {
    const runs = newest(living, "rows", id), draws = newest(living, "faces", id), face = draws?.faces[id].face;
    const [, , , , , , error, waits] = runs?.rows[id].row ?? [], refused = all.find(({ verdicts }) => verdicts[kind])?.verdicts[kind].error;
    const said = refused ?? runs?.errors[id] ?? error ?? face?.error ?? face?.media_error;
    const trouble = said ?? (!runs || !face?.card ? "it is not drawn"
      : pictured.includes(id) && !shows(draws, face.card.face ?? face.card.root) ? waits ? "it still waits for its picture" : "it shows no picture" : null);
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
