import { plugin } from "bun";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { called, families } from "../website/make/kinds.js";
import { groupOf } from "../website/site/docs/engine/desk.js";
import { cut } from "../website/site/docs/engine/script.js";
import { opened } from "../website/site/docs/engine/sheet.js";
import { running } from "../website/site/docs/runs.js";
import { wrongIn } from "./faces.js";
import { words as said } from "./markdown.js";
import { aim, contents, fileOf, folder, keyOf, pages as gathered, projectAt } from "./pages.js";
import { core, fields, read, root, text, toolkit } from "./source.js";

const faults = new Set(), examples = join(folder, "examples"), pages = gathered();
const fault = (page, line, words) => faults.add(`docs/${page.slug ? page.slug + ".md" : page}${line ? ":" + line : ""}  ${words}`);

globalThis[Symbol.for("gemma.ui")] = toolkit;
globalThis[Symbol.for("gemma.core")] = core;
Object.assign(globalThis[Symbol.for("gemma.media")], { card: { limits: {} }, columnOf: () => [] });
globalThis[Symbol.for("gemma.connect")] = () => ({});
plugin({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^@gemma\// }, ({ path }) => {
      const [, name, ...rest] = path.split("/"), way = [".", ...rest].join("/"), { exports = "./index.js" } = read(`libraries/${name}/package.json`);
      return { path: join(root, "libraries", name, exports[way] ?? (rest.length ? way : exports)) };
    });
  },
});

const { ui, gp, instruments } = toolkit;
const own = value => Object.getOwnPropertyNames(value).filter(name => !["constructor", "build"].includes(name));
const drawn = {};
gp.canvas(({ draw }) => { drawn.draw = own(Object.getPrototypeOf(draw)); }, { width: 9, height: 9 }).build(9, 9);
instruments.face(9, 9, p => { drawn.tools = own(p).filter(name => !["draw", "width", "height"].includes(name)); }).build(9, 9);
const prefixed = (prefix, names) => names.map(name => prefix + name);
const elements = own(Object.getPrototypeOf(gp.div()));
const known = {
  core: Object.keys(core),
  ui: prefixed("ui.", Object.keys(ui)), gp: prefixed("gp.", Object.keys(gp)), instruments: prefixed("instruments.", Object.keys(instruments)),
  element: prefixed(".", elements), draw: prefixed("draw.", drawn.draw), tools: prefixed("p.", drawn.tools),
};

const piece = (file, from, to) => text(file).split(from)[1].split(to)[0];
const abilities = [...piece("src/steps.ts", "const abilities = {", "class Past").matchAll(/^\s+get (\w+)\(\)/gm)].map(([, name]) => name);
const display = piece("src/cards.ts", "const context = Object.freeze({", "cardError = ");
const shown = ["config", "ports", "outputs", "allOutputs", "trace", ...[...display.matchAll(/^ {10}(?:get )?(\w+)\(/gm)].map(([, name]) => name)];

const listed = contents(pages.get("index")).flatMap(({ pages }) => pages.map(({ slug }) => slug));
const coming = listed.filter(name => !pages.has(name));
for (const name of pages.keys()) if (name !== "index" && !listed.includes(name)) fault(name + ".md", 0, "is not in index.md");
if (coming.length) fault("index.md", 0, "names pages that are not there: " + coming.join(", "));

const headings = new Map(), rows = new Map();
for (const page of pages.values()) {
  for (const fence of page.fences) for (const { line, wrong } of [fence, ...fence.rows ?? []]) if (wrong) fault(page, line, wrong);
  if (page.title === undefined) fault(page, 1, "does not begin with a title");
  for (const name of page.after) if (!pages.has(name)) fault(page, 1, "comes after an unknown page: " + name);
  for (const { name, level, line, said } of page.headings) {
    if (level === 2 && said.length >= 60) fault(page, line, "a heading that is too long");
    if (name) headings.set(name, [...headings.get(name) ?? [], `${page.slug}.md:${line}`]);
  }
  for (const { rows: told } of page.tables) for (const { signs = [], line } of told) for (const sign of signs) rows.set(keyOf(sign), [...rows.get(keyOf(sign)) ?? [], `${page.slug}.md:${line}`]);
  for (const { type, to, line } of page.parts) {
    if (type === "image" && !existsSync(join(folder, to))) fault(page, line, "a picture that is not there: " + to);
    if (type !== "link" || /^(https?|at):/.test(to)) continue;
    const { page: name = page.slug, id } = aim(to) ?? { page: "" }, there = pages.get(name);
    if (there ? id && !there.ids.has(id) : !coming.includes(name)) fault(page, line, "a link to nowhere: " + to);
  }
}

for (const [group, names] of Object.entries(known)) {
  for (const name of names) {
    const places = headings.get(name) ?? [];
    if (!places.length && !rows.has(name)) fault("", 0, `nothing explains ${name} (${group})`);
    if (places.length > 1) fault(places[1], 0, `explains ${name} again, as ${places[0]} does`);
  }
}
const cells = (name, row) => pages.get(name).tables.flatMap(({ rows }) => rows).filter(row ?? (() => true));
const coded = parts => parts.filter(({ type }) => type === "code").map(({ text }) => text);
const table = (name, names, what) => {
  const told = new Set([...pages.get(name).headings.map(({ name }) => name), ...cells(name).flatMap(({ signs = [] }) => signs.map(keyOf))]);
  for (const one of names) if (!told.has(one)) fault(name + ".md", 0, `leaves out ${what} ${one}`);
};
table("definition", fields, "the field");
table("faces", shown, "what display gets:");
const given = cells("execute").flatMap(row => coded(row.flat()));
for (const name of abilities) if (!given.includes(name)) fault("execute.md", 0, "leaves out what execute gets: " + name);

const objects = { ui, gp, instruments, transforms: core.transforms, vectors: core.vectors, draw: Object.fromEntries(drawn.draw.map(name => [name, 1])) };
function names(page, line, code) {
  for (const [, object, name] of code.matchAll(/(?<![\w.$/])(ui|gp|instruments|transforms|vectors|draw)\.(\w+)/g))
    if (!(name in objects[object])) fault(page, line, `${object}.${name} does not exist`);
}
for (const page of pages.values()) {
  for (const { type, text, line } of page.parts) if (type === "code") names(page, line, text);
  for (const { kind, body, line } of page.fences) if (kind === "js") names(page, line, body.join("\n"));
}

const files = (path = "") => readdirSync(join(examples, path), { withFileTypes: true })
  .flatMap(item => item.isDirectory() ? files(join(path, item.name)) : join(path, item.name));
const sources = files().filter(file => file.endsWith(".js")), used = new Set();
for (const file of sources) {
  const code = readFileSync(join(examples, file), "utf8"), page = "examples/" + file;
  names(page, 0, code);
  code.split("\n").forEach((line, i) => line.length > 100 && fault(page, i + 1, "a line that is too long"));
  if (/(^|\s)\/\/|\/\*/.test(code.replace(/"[^"\n]*"|`[^`]*`/g, ""))) fault(page, 0, "a comment");
  for (const [, list] of code.matchAll(/import \{([^}]*)\} from "@gemma\/core"/g))
    for (const name of list.split(",").map(name => name.trim()).filter(Boolean))
      if (!(name in core)) fault(page, 0, `imports ${name}, which @gemma/core does not have`);
      else if (code.split(RegExp(`\\b${name}\\b`)).length < 3) fault(page, 0, `imports ${name} and does not use it`);
}

const modules = new Map(), load = path => modules.get(path) ?? modules.set(path, import(path).then(module => module.default)).get(path);
const nodeOf = words => {
  const path = join(examples, words + ".js"), found = called(words);
  return existsSync(path) ? { kind: basename(words), path, own: true } : found && { kind: found.kind, path: found.file };
};

const groups = specs => Object.fromEntries(Object.entries(specs).filter(([, spec]) => Object(spec).variadic));
const grouped = inputs => Object.fromEntries(Object.keys(groups(inputs)).map(key => [key, [key + "0"]]));
const has = (specs, key) => key in specs || !!groupOf(groups(specs), key);

const scenes = new Map();
function scene(page, line, more, error) {
  const key = JSON.stringify(more);
  if (!scenes.has(key)) scenes.set(key, { page, line, more, error });
}
function open(page, line, parts, more, error) {
  const nodes = Object.entries(parts).map(([id, { kind, values }]) => ({ id, kind, values }));
  const files = Object.fromEntries(Object.values(parts).filter(({ own }) => own).map(({ kind, path }) => [kind + ".js", readFileSync(path, "utf8")]));
  scene(page, line, { nodes, files, ...more }, error);
}
function project(page, line, path, paneled) {
  const home = projectAt(path), whole = JSON.parse(readFileSync(join(home, "workspace.json"), "utf8")), { nodes, cables, groups } = opened(whole);
  const files = Object.fromEntries(readdirSync(home, { recursive: true, withFileTypes: true }).filter(item => item.isFile())
    .map(item => join(item.parentPath, item.name)).map(file => [file.slice(home.length + 1), readFileSync(file, "utf8")]));
  scene(page, line, { nodes: nodes.map(({ id, kind, config }) => ({ id, kind, config })), cables, groups, files: running(files), ...paneled && { panel: whole.panel }, at: 1.5 });
}

async function portsOf(page, line, words, options) {
  const node = nodeOf(words);
  if (!node) return void fault(page, line, "an unknown node: " + words);
  if (node.own) used.add(words + ".js");
  const def = await load(node.path), settings = { ...def.config }, set = { config: {}, inputs: {} }, values = {};
  for (const [key, value] of Object.entries(options)) {
    const file = fileOf(value);
    if (file && !existsSync(join(examples, file))) fault(page, line, "an unknown file: " + file);
    if (file) used.add(file);
    values[key] = file ? readFileSync(join(examples, file), "utf8").trimEnd() : value;
    if (key in settings) settings[key] = set.config[key] = values[key];
  }
  const shapes = {}, make = (spec, more) => typeof spec === "function" ? spec({ config: settings, ...more }) : spec ?? {};
  const inputs = make(def.inputs);
  for (const [key, spec] of Object.entries(inputs)) {
    const { input, variadic, value = null } = Object(spec);
    shapes[key] = variadic ? [variadic] : input ?? spec;
    if (value !== null && !variadic && !(key in settings)) settings[key] = value;
  }
  Object.assign(settings, options);
  const outputs = make(def.outputs, { connected: [], shapes, names: grouped(inputs) });
  for (const [key, value] of Object.entries(options)) {
    if (key in (def.config ?? {})) continue;
    if (has(inputs, key)) set.inputs[key] = value;
    else fault(page, line, `${words} has neither an input nor a setting ${key}`);
  }
  return { ...node, ...set, values, port: def.config?.port, takes: key => has(inputs, key), gives: key => has(outputs, key), outputs: Object.keys(outputs) };
}

const shots = {}, troubles = JSON.parse(readFileSync(join(examples, "faults.json"), "utf8")), met = new Set();
function states(kind, state, value) {
  const [home, stem] = kind.includes("#") ? kind.slice(7).split("#") : ["", kind];
  ((shots[home] ??= {})[stem] ??= {})[state] = value;
}
function trouble({ path, values }) {
  const key = [path, ...Object.entries(values).filter(([key]) => key !== "at").map(([key, value]) => `${key}=${value}`)].join(" ");
  if (key in troubles) met.add(key);
  return troubles[key];
}
const label = (page, { line }) => `${page.slug}-${line}`;
const feeders = { number: ["@gemma/basics#number", "value"], boolean: ["@gemma/basics#toggle", "on"], string: ["@gemma/basics#text", "text"], object: ["given", "value"] };
const fed = (id, values, nodes) => Object.fromEntries(Object.entries(values).filter(([, value]) => value !== null && value !== undefined).map(([port, value]) => {
  const [kind, output] = feeders[typeof value], from = `${id}>${port}`;
  nodes[from] = { kind, settings: { [output]: value } };
  return [port, `${from}.${output}`];
}));
function state({ kind, config, inputs }, more) {
  const nodes = {};
  return { kind, inputs: fed("", inputs, nodes), settings: config, nodes, ...more };
}

async function graph(page, block) {
  const parts = new Map(), cables = [];
  for (const { line, from, to, id, path, values } of block.rows) {
    if (from) cables.push([line, from.node, from.port, to.node, to.port]);
    else if (id) parts.set(id, await portsOf(page, line, path, values));
  }
  for (const [line, from, out, to, into] of cables) {
    const [source, target] = [parts.get(from), parts.get(to)];
    if (!source || !target) { fault(page, line, "a cable to an unknown node"); continue; }
    if (!source.gives(out)) fault(page, line, `${from} has no output ${out}`);
    if (!target.takes(into)) fault(page, line, `${to} has no input ${into}`);
  }
  const nested = (id, nodes, path = []) => {
    if (path.includes(id)) return null;
    const { kind, config, inputs } = parts.get(id), all = fed(id, inputs, nodes);
    for (const [, from, port, to, into] of cables) {
      if (to !== id) continue;
      if (!(nodes["@" + from] = nested(from, nodes, [...path, id]))) return null;
      all[into] = `@${from}.${port}`;
    }
    return { kind, inputs: all, settings: config };
  };
  if ([...parts.values()].includes(undefined)) return;
  open(page, block.line, Object.fromEntries(parts), { cables: cables.map(([, from, out, to, into]) => ({ from: { node: from, port: out }, to: { node: to, port: into } })) });
  for (const [id, { kind }] of parts) {
    if (cables.some(([, from]) => from === id)) continue;
    const nodes = {}, last = nested(id, nodes);
    if (last) states(kind, `${label(page, block)}-${id}`, { ...last, nodes, after: 0.5 });
  }
}

const extra = JSON.parse(readFileSync(join(examples, "shaders/shots.json"), "utf8"));
function shader(page, block) {
  const file = block.path + ".wgsl", stem = block.path.replace("shaders/", ""), { kind = "@gemma/graphics#shader", inputs = {}, settings = {}, nodes = {} } = extra[stem] ?? {};
  if (!existsSync(join(examples, file))) return fault(page, block.line, "an unknown shader: " + block.path);
  used.add(file);
  const source = readFileSync(join(examples, file), "utf8").trimEnd();
  open(page, block.line, { a: { kind, values: { ...settings, source, ...block.values } } });
  const more = { ...nodes }, own = fed("", block.values, more);
  states(kind, label(page, block), { inputs: { ...inputs, ...own }, settings: { ...settings, source }, nodes: more, after: 0.5 });
}

async function part(page, { path, line }) {
  const [file, name] = path.split("#"), full = join(examples, file + ".js");
  if (!existsSync(full)) return fault(page, line, "an unknown example: " + file);
  used.add(file + ".js");
  const code = readFileSync(full, "utf8");
  if (name && !cut(code, name)) fault(page, line, `${file} has no part ${name}`);
}

const stored = files().filter(file => file.endsWith(".json")).map(file => JSON.parse(readFileSync(join(examples, file), "utf8")));
const partly = (whole, part) => Object.entries(part).every(([key, value]) => Bun.deepEquals(whole[key], value));
const holds = (whole, part) => Object(whole) === whole && (partly(whole, part) || Object.values(whole).some(value => holds(value, part)));

const counted = new Set();
const kinds = {
  async step(page, block) {
    const { at = 0.5, ...options } = block.values, node = await portsOf(page, block.line, block.path, options);
    if (!node) return;
    const error = trouble(block);
    open(page, block.line, { a: node }, { at }, error);
    states("given", label(page, block), state(node, { after: at, error }));
  },
  async bench(page, block) {
    const { at = 0.5, ...options } = block.values, node = await portsOf(page, block.line, block.path, options);
    if (!node) return;
    const error = trouble(block);
    open(page, block.line, { a: node }, { at }, error);
    if (!Object.keys(block.values).length) return;
    if (node.port) node.config.port = 4100 + block.line;
    states(node.kind, label(page, block), state(node, { after: at, error }));
  },
  async node(page, block) { for (const row of block.path ? [block] : block.rows) if (!row.wrong) await kinds.bench(page, row); },
  ticks: (page, block) => kinds.bench(page, { ...block, values: { ...block.values, ...Object.fromEntries(block.rows.filter(({ wrong }) => !wrong).map(({ port, values }) => [port, values[0]])) } }),
  graph(page, block) {
    if (!block.path) return graph(page, block);
    if (projectAt(block.path)) project(page, block.line, block.path);
    else fault(page, block.line, "an unknown project: " + block.path);
  },
  project(page, block) {
    if (!existsSync(join(examples, block.path, "workspace.json"))) return fault(page, block.line, "an unknown project: " + block.path);
    for (const file of files(block.path)) used.add(file);
    project(page, block.line, block.path);
  },
  panel(page, block) {
    const file = join(examples, block.path, "workspace.json");
    if (existsSync(file) && JSON.parse(readFileSync(file, "utf8")).panel) project(page, block.line, block.path, true);
    else fault(page, block.line, "a project without a panel: " + block.path);
  },
  js(page, block) { if (block.path) return part(page, block); },
  shader, wgsl: (page, block) => block.path ? shader(page, block) : undefined,
  async repair(page, block) {
    const tries = join(examples, block.path, "tries.json");
    if (!existsSync(tries)) return fault(page, block.line, "an unknown repair: " + block.path);
    for (const name of ["broken.js", "fixed.js"]) used.add(`${block.path}/${name}`);
    JSON.parse(readFileSync(tries, "utf8")).forEach((inputs, i) => {
      open(page, block.line, { a: { kind: basename(block.path), path: join(examples, block.path, "fixed.js"), own: true, values: inputs } });
      states("given", `${label(page, block)}-${i}`, state({ kind: basename(block.path), inputs }));
    });
  },
  fit(page, block) {
    for (const { line, pair = [] } of block.rows) for (const kind of pair)
      try { Function(...Object.keys(core), "return " + kind)(...Object.values(core)); } catch (error) { fault(page, line, `${kind}: ${error.message}`); }
  },
  exports(page, block) {
    if (block.path) return ["types", "ui", "gp", "instruments", "methods", "draw", "p"].includes(block.path) || fault(page, block.line, "an unknown list: " + block.path);
    for (const { line, names } of block.rows) for (const name of names) {
      if (!headings.has(name) && !rows.has(name)) fault(page, line, "no page explains " + name);
      if (page.slug !== "reference") continue;
      if (counted.has(name)) fault(page, line, "lists it twice: " + name);
      counted.add(name);
    }
  },
  json(page, block) {
    let value;
    try { value = JSON.parse(block.body[0][0] === "{" ? block.body.join("\n") : `{${block.body.join("\n")}}`); } catch (error) { return fault(page, block.line, "no JSON: " + error.message); }
    if (!stored.some(file => holds(file, value))) fault(page, block.line, "JSON that stands in no example");
  },
  files() {}, terminal() {}, md() {},
};

for (const page of pages.values()) {
  for (const block of page.fences) {
    if (!Object.hasOwn(kinds, block.kind)) fault(page, block.line, "an unknown block: " + block.kind);
    else if (!block.wrong) await kinds[block.kind](page, block);
  }
}
async function saved(file, home) {
  const page = "examples/" + file, whole = JSON.parse(readFileSync(join(examples, file), "utf8")), near = file.match(/^projects\/[^/]+\/(libraries\/[^/]+)/)?.[1] ?? "nodes";
  const pathOf = kind => kind.startsWith("@gemma/") ? called(kind.split("#")[1])?.file : kind.includes("#")
    ? join(home, "libraries", ...kind.split("#")) + ".js" : join(home, near, kind + ".js");
  async function meet({ kind, config }, ways) {
    const path = pathOf(kind);
    if (!path || !existsSync(path)) return void fault(page, 0, "an unknown node: " + kind);
    const def = await load(path), own = { ...def.config, ...def.channel && { [def.channel]: null, description: "", icon: "", category: "" } }, settings = { ...own, ...config };
    const make = (spec, more) => typeof spec === "function" ? spec({ config: settings, ...more }) : spec ?? {};
    const into = make(def.inputs), names = grouped(into), shapes = new Proxy({}, { get: (_, key) => names[key]?.map(() => core.any()) ?? core.any() });
    const out = make(def.outputs, { connected: ways.into, shapes, names });
    for (const key of Object.keys(config)) if (!(key in own) && !has(into, key)) fault(page, 0, `${kind} has no setting ${key}`);
    for (const key of ways.into) if (!has(into, key)) fault(page, 0, `${kind} has no input ${key}`);
    for (const key of ways.out) if (!has(out, key)) fault(page, 0, `${kind} has no output ${key}`);
  }
  const all = basename(file) !== "shots.json" ? [whole] : Object.entries(whole).flatMap(([stem, { nodes, ...states }]) =>
    Object.values(states).map(state => ({ nodes: { ...nodes, ...state.nodes, [stem]: { kind: stem, ...state, nodes: undefined } } })));
  for (const { nodes, cables } of all.map(opened)) {
    const ends = (side, id) => cables.filter(cable => cable[side].node === id).map(cable => cable[side].port);
    for (const node of nodes) await meet(node, { into: ends("to", node.id), out: ends("from", node.id) });
  }
}
for (const file of files()) {
  const home = file.match(/^projects\/[^/]+/)?.[0];
  if (home && file.endsWith(".json") && !file.endsWith("package.json")) await saved(file, join(examples, home));
}
for (const file of files()) if (/^(nodes|steps|shaders|repairs).*\.(js|wgsl)$/.test(file) && !used.has(file)) fault("examples/" + file, 0, "stands on no page");

for (const name of known.core) if (!counted.has(name) && !["types", "reference"].some(page => pages.get(page).headings.some(heading => heading.name === name))) fault("reference.md", 0, "leaves out " + name);
for (const key of Object.keys(troubles)) if (!met.has(key)) fault("examples/faults.json", 0, "no page shows " + key);

const bare = code => Function("return " + code)();
const plans = bare(text("src/sound.ts").match(/const kinds = (\{[^]*?\n  \});/)[1]);
for (const [kind, { fixed, one, many, numbers }] of Object.entries(plans)) {
  const [row = []] = cells("sound", ([first]) => said(first) === `"${kind}"`), given = coded(row[1] ?? []).filter(name => /^\w+$/.test(name)).sort();
  const takes = [...Object.keys(fixed ?? {}), ...numbers ?? ["levels"], ...one || many ? ["from"] : [], ...kind === "clip" ? ["loop"] : []].sort();
  if (!Bun.deepEquals(given, takes)) fault("sound.md", 0, `gives the sound ${kind} the options ${given.join(", ")} and not ${takes.join(", ")}`);
}
for (const [title, file] of Object.entries({ Shader: "graphics/program", Deform: "scene/deform", "Surface Shader": "scene/shades", Force: "scene/pushes" })) {
  const [, pictures, lists] = text(`libraries/${file}.ts`).match(/most(?::| =) \{ textures: (\d+), lists: (\d+) \}/);
  if (!cells("shaders", row => Bun.deepEquals(row.map(said), [title, pictures, lists])).length) fault("shaders.md", 0, `does not say that ${title} takes ${pictures} pictures and ${lists} lists`);
}
const [stand, optics] = ["stand", "optics"].map(name => bare(text("libraries/scene/view.ts").match(new RegExp(`export const ${name} = (\\{.*\\});`))[1]));
for (const [name, value] of Object.entries({ ...stand, ...optics })) {
  const worth = JSON.stringify(value).replaceAll(",", ", ");
  if (!cells("scene", row => said(row[0]) === name && said(row.at(-1)) === worth).length) fault("scene.md", 0, `does not say that a camera has the ${name} ${worth}`);
}
for (const [source, page] of Object.entries({ "src/shot.rs": "shots", "src/shot/demos.rs": "shots", "src/export.rs": "command-line", "src/profile.rs": "command-line" })) {
  const usage = text(source).match(/USAGE: &str = "([^]*?)";/)[1], told = coded(pages.get(page).parts);
  for (const [option] of usage.matchAll(/--[a-z]+/g)) if (!told.includes(option)) fault(page + ".md", 0, `leaves out ${option} of ${source}`);
}

const letter = read("docs/examples/letter/latest.json"), minerals = read("src/release/minerals.json");
const verified = Bun.spawnSync([process.execPath, join(examples, "letter/verify.js")]).stdout.toString();
if (letter.name !== minerals[letter.version.split(".")[2]]) fault("examples/letter/latest.json", 0, "has another name than its version");
if (!verified.includes("is real") || !text("src/release/update.rs").includes('"{version} {name} {} {size} {sha256}", kind()')) fault("examples/letter", 0, "is not signed as Gemma wants it");

const words = join(folder, "words.json");
if (existsSync(words)) {
  const every = new Set([...headings.keys(), ...rows.keys()]);
  for (const key of Object.keys(JSON.parse(readFileSync(words, "utf8")))) {
    const { page: name, id } = aim(key) ?? {}, page = pages.get(name);
    if (!every.has(key) && !(page && (!id || page.ids.has(id)))) fault("words.json", 0, "leads nowhere: " + key);
  }
}

const [stage] = process.argv.slice(2);
if (stage) {
  rmSync(stage, { recursive: true, force: true });
  mkdirSync(stage, { recursive: true });
  cpSync(examples, stage, { recursive: true });
  for (const name of ["package.json", "bun.lock", "libraries"]) cpSync(join(root, name), join(stage, name), { recursive: true });
  symlinkSync(join(root, "node_modules"), join(stage, "node_modules"));
  writeFileSync(join(stage, "nodes/given.js"), `import { any } from "@gemma/core";
export default { name: "Given", config: { value: null }, outputs: { value: any() }, execute: ({ config }) => ({ value: config.value }) };\n`);
  for (const file of files()) if (/^(steps\/.*|repairs\/.*\/fixed)\.js$/.test(file))
    writeFileSync(join(stage, "nodes", basename(file.replace("/fixed", ""))), `export { default } from "../${file}";\n`);
  const mine = JSON.parse(readFileSync(join(examples, "nodes/shots.json"), "utf8"));
  for (const [stem, more] of Object.entries(shots[""] ?? {})) mine[stem] = { ...mine[stem], ...more };
  writeFileSync(join(stage, "nodes/shots.json"), JSON.stringify(mine));
  for (const { id: family } of families) writeFileSync(join(stage, "libraries", family, "shots.json"), JSON.stringify(shots[family] ?? {}));
  const names = [...Object.keys(mine), ...families.flatMap(({ id: family }) => Object.keys(shots[family] ?? {}).map(stem => `@gemma/${family}#${stem}`))];
  const others = readdirSync(join(examples, "nodes")).filter(name => name.endsWith(".js")).map(name => name.slice(0, -3));
  writeFileSync(join(stage, "names"), [...new Set([...names, ...others])].join("\n") + "\n");
} else {
  for (const { page, line, more, error } of scenes.values()) {
    const wrong = await wrongIn(more).catch(({ message }) => [message]);
    if (error && !wrong.length) fault(page, line, `has no fault, and examples/faults.json has “${error}”`);
    for (const said of wrong) if (said !== error) fault(page, line, "has a fault: " + said);
  }
  for (const line of faults) console.log(line);
  console.log(faults.size ? `${faults.size} faults` : `${pages.size} pages, ${sources.length} examples, no fault`);
  process.exit(faults.size ? 1 : 0);
}
