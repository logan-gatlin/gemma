import { plugin } from "bun";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { folder, pages } from "./pages.js";
import { core, fields, read, root, text, toolkit } from "./source.js";

const faults = new Set(), examples = join(folder, "examples");
const fault = (page, line, words) => faults.add(`docs/${page.file ?? page}${line ? ":" + line : ""}  ${words}`);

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
  element: prefixed(".", elements), draw: prefixed("draw.", drawn.draw), tools: drawn.tools,
};

const piece = (file, from, to) => text(file).split(from)[1].split(to)[0];
const abilities = [...piece("src/steps.js", "const abilities = {", "class Past").matchAll(/^\s+get (\w+)\(\)/gm)].map(([, name]) => name);
const display = piece("src/cards.js", "const context = Object.freeze({", "cardError = ");
const shown = ["config", "ports", "output", "accent", "trace", ...[...display.matchAll(/^ {10}(?:get )?(\w+)\(/gm)].map(([, name]) => name)];

const index = pages.find(page => page.file === "index.md"), at = file => pages.find(page => page.file === file);
const listed = index.prose.flatMap(({ text }) => text.match(/^- \[[^\]]+\]\((\S+\.md)\)/)?.[1] ?? []);
const coming = listed.filter(file => !at(file));
for (const { file } of pages) if (file !== "index.md" && !listed.includes(file)) fault(file, 0, "is not in index.md");
if (coming.length) fault("index.md", 0, "names pages that are not there: " + coming.join(", "));

const headings = new Map(), rows = new Map();
for (const page of pages) {
  if (page.open) fault(page, page.open, "a block without an end");
  if (page.headings[0]?.level !== 1) fault(page, 1, "does not begin with a title");
  for (const name of page.after) if (!at(name + ".md")) fault(page, 1, "comes after an unknown page: " + name);
  for (const { name, level, line, words } of page.headings) {
    if (level === 2 && words.length >= 60) fault(page, line, "a heading that is too long");
    if (name && level === 3) headings.set(name, [...headings.get(name) ?? [], `${page.file}:${line}`]);
  }
  for (const { name, line } of page.rows) rows.set(name, [...rows.get(name) ?? [], `${page.file}:${line}`]);
  for (const { text, line } of page.prose) {
    for (const [, link] of text.matchAll(/\]\(([^)\s]+)\)/g)) {
      if (/^(https?|at):/.test(link)) continue;
      const [file, anchor] = link.split("#"), to = file ? at(file) : page;
      if (!to) coming.includes(file) || fault(page, line, "a link to nowhere: " + link);
      else if (anchor && !to.headings.some(heading => heading.anchor === anchor)) fault(page, line, "a link to nowhere: " + link);
    }
  }
}

for (const [group, names] of Object.entries(known)) {
  for (const name of names) {
    const places = headings.get(name) ?? [];
    if (!places.length && !rows.has(name)) fault("", 0, `nothing explains ${name} (${group})`);
    if (places.length > 1) fault(places[1], 0, `explains ${name} again, as ${places[0]} does`);
  }
}
const table = (file, names, what) => {
  const told = new Set([...at(file).rows, ...at(file).headings].map(({ name }) => name));
  for (const name of names) if (!told.has(name)) fault(file, 0, `leaves out ${what} ${name}`);
};
table("definition.md", fields, "the field");
table("faces.md", shown, "what display gets:");
const given = at("execute.md").prose.filter(({ text }) => text.startsWith("|")).flatMap(({ text }) => [...text.matchAll(/`(\w+)`/g)].map(([, name]) => name));
for (const name of abilities) if (!given.includes(name)) fault("execute.md", 0, "leaves out what execute gets: " + name);

const objects = { ui, gp, instruments, transforms: core.transforms, vectors: core.vectors, draw: Object.fromEntries(drawn.draw.map(name => [name, 1])) };
function names(page, line, code) {
  for (const [, object, name] of code.matchAll(/(?<![\w.$/])(ui|gp|instruments|transforms|vectors|draw)\.(\w+)/g))
    if (!(name in objects[object])) fault(page, line, `${object}.${name} does not exist`);
}
for (const page of pages) {
  for (const { text, line } of page.prose) for (const [, code] of text.matchAll(/`([^`]+)`/g)) names(page, line, code);
  for (const { kind, body, line } of page.blocks) if (kind === "js") names(page, line, body.join("\n"));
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

const families = ["basics", "data", "devices", "graphics", "math", "motion", "scene", "signals", "sound"];
const titles = new Map(), modules = new Map();
for (const family of families) {
  for (const [stem, file] of Object.entries(read(`libraries/${family}/package.json`).gemma.nodes)) {
    const path = join(root, "libraries", family, file), title = readFileSync(path, "utf8").match(/^  (?:.*,\s*)?name:\s*"([^"]+)"/m)?.[1];
    titles.set(title, { kind: `@gemma/${family}#${stem}`, path });
  }
}
const byKind = kind => [...titles.values()].find(node => node.kind === kind);
const load = path => modules.get(path) ?? modules.set(path, import(path).then(module => module.default)).get(path);
const nodeOf = words => /^(nodes|steps)\//.test(words)
  ? { kind: words.replace(/^nodes\//, ""), path: join(examples, words + ".js") } : titles.get(words);

async function portsOf(page, line, words, options) {
  const node = nodeOf(words);
  if (!node || !existsSync(node.path)) return void fault(page, line, "an unknown node: " + words);
  if (/^(nodes|steps)\//.test(words)) used.add(words + ".js");
  const def = await load(node.path), settings = { ...def.config }, set = { config: {}, inputs: {} };
  for (const [key, value] of Object.entries(options)) {
    const file = typeof value === "string" && value.match(/^@(shaders\/.*)/)?.[1];
    if (file) used.add(file);
    if (key in settings) settings[key] = set.config[key] = file ? readFileSync(join(examples, file), "utf8").trimEnd() : value;
  }
  const shapes = {}, make = spec => typeof spec === "function" ? spec({ config: settings, connected: [], shapes }) : spec ?? {};
  const inputs = make(def.inputs);
  for (const [key, spec] of Object.entries(inputs)) {
    const { input, variadic, value = null } = Object(spec);
    shapes[key] = input ?? spec;
    if (value !== null && !variadic && !(key in settings)) settings[key] = value;
  }
  Object.assign(settings, options);
  const outputs = make(def.outputs);
  const member = (specs, key) => key in specs || /\d$/.test(key) && specs[key.replace(/\d+$/, "")]?.variadic;
  for (const [key, value] of Object.entries(options)) {
    if (key in (def.config ?? {})) continue;
    if (member(inputs, key)) set.inputs[key] = value;
    else fault(page, line, `${words} has neither an input nor a setting ${key}`);
  }
  return { ...node, ...set, port: def.config?.port, takes: key => member(inputs, key), gives: key => member(outputs, key), outputs: Object.keys(outputs) };
}

const shots = {}, troubles = JSON.parse(readFileSync(join(examples, "faults.json"), "utf8")), met = new Set();
function states(kind, state, value) {
  const [home, stem] = kind.includes("#") ? kind.slice(7).split("#") : ["", kind];
  ((shots[home] ??= {})[stem] ??= {})[state] = value;
}
function trouble({ path, options }) {
  const key = [path, ...Object.entries(options).filter(([key]) => key !== "at").map(([key, value]) => `${key}=${value}`)].join(" ");
  if (!(key in troubles)) return {};
  met.add(key);
  return { error: troubles[key] };
}
const label = (page, { line }) => `${page.file.replace(".md", "")}-${line}`;
const feed = value => value === null || value === undefined ? undefined
  : typeof value === "object" ? { node: "given", config: { value } } : value;
const fed = inputs => Object.fromEntries(Object.entries(inputs).map(([key, value]) => [key, feed(value)]).filter(([, value]) => value !== undefined));

async function graph(page, block) {
  const parts = new Map(), cables = [];
  for (const [i, text] of block.body.entries()) {
    const line = block.line + i + 1, cable = text.match(/^(\w+)\.(\w+) -> (\w+)\.(\w+)$/), node = text.match(/^(\w+): ([^=]+?)((?: \w+=.*)?)$/);
    if (cable) cables.push([line, ...cable.slice(1)]);
    else if (node) {
      const { options } = blockTools.options(node[3]);
      parts.set(node[1], await portsOf(page, line, node[2], options));
    } else if (text.trim()) fault(page, line, "neither a node nor a cable: " + text);
  }
  for (const [line, from, out, to, into] of cables) {
    const [source, target] = [parts.get(from), parts.get(to)];
    if (!source || !target) { fault(page, line, "a cable to an unknown node"); continue; }
    if (!source.gives(out)) fault(page, line, `${from} has no output ${out}`);
    if (!target.takes(into)) fault(page, line, `${to} has no input ${into}`);
  }
  const nested = (id, path = []) => {
    if (path.includes(id)) return null;
    const { config, inputs } = parts.get(id), all = fed(inputs);
    for (const [, from, port, to, into] of cables) {
      if (to !== id) continue;
      const source = nested(from, [...path, id]);
      if (!source) return null;
      all[into] = { node: parts.get(from).kind, port, ...source };
    }
    return { config, inputs: all };
  };
  if ([...parts.values()].includes(undefined)) return;
  for (const [id, { kind }] of parts) {
    if (cables.some(([, from]) => from === id)) continue;
    const state = nested(id);
    if (state) states(kind, `${label(page, block)}-${id}`, { ...state, at: 0.5 });
  }
}

const blockTools = {
  options: words => ({ options: Object.fromEntries((words.match(/(?:[^\s"]|"[^"]*")+/g) ?? []).map(word => {
    const [key, value] = word.split(/=(.*)/s);
    try { return [key, JSON.parse(value)]; } catch { return [key, value]; }
  })) }),
};

const extra = JSON.parse(readFileSync(join(examples, "shaders/shots.json"), "utf8"));
function shader(page, block) {
  const file = block.path + ".wgsl", stem = block.path.replace("shaders/", ""), { node = "@gemma/graphics#shader", inputs = {}, options = {} } = extra[stem] ?? {};
  if (!existsSync(join(examples, file))) return fault(page, block.line, "an unknown shader: " + block.path);
  used.add(file);
  const source = readFileSync(join(examples, file), "utf8").trimEnd();
  states(node, label(page, block), { config: { ...options, source }, inputs: { ...inputs, ...fed(block.options) }, at: 0.5 });
}

async function part(page, { path, line }) {
  const [file, name] = path.split("#"), full = join(examples, file + ".js");
  if (!existsSync(full)) return fault(page, line, "an unknown example: " + file);
  used.add(file + ".js");
  const code = readFileSync(full, "utf8");
  if (name && !RegExp(`^(?:export )?(?:async )?(?:const|let|function) \\b${name}\\b`, "m").test(code) && !RegExp(`^  (?:async )?${name}\\b`, "m").test(code))
    fault(page, line, `${file} has no part ${name}`);
}

const stored = files().filter(file => file.endsWith(".json")).map(file => JSON.parse(readFileSync(join(examples, file), "utf8")));
const holds = (whole, part) => Bun.deepEquals(whole, part) || Object(whole) === whole && Object.values(whole).some(value => holds(value, part));

const counted = new Set();
const kinds = {
  async step(page, block) {
    const { at = 0.5, ...options } = block.options, node = await portsOf(page, block.line, block.path, options);
    if (node) states("given", label(page, block), { module: block.path + ".js", config: node.config, inputs: fed(node.inputs), at, ...trouble(block) });
  },
  async bench(page, block) {
    const { at = 0.5, ...options } = block.options, node = await portsOf(page, block.line, block.path, options);
    if (!node || !Object.keys(block.options).length) return;
    if (node.port) node.config.port = 4100 + block.line;
    states(node.kind, label(page, block), { config: node.config, inputs: fed(node.inputs), at, ...trouble(block) });
  },
  async node(page, block) {
    if (block.path) return kinds.bench(page, block);
    for (const [i, words] of block.body.entries()) {
      const [, path, more] = words.match(/^([^=]+?)((?: \w+=.*)?)$/);
      await kinds.bench(page, { line: block.line + i + 1, path, ...blockTools.options(more) });
    }
  },
  async ticks(page, block) {
    const first = Object.fromEntries(block.body.filter(line => line.includes("=")).map(line => {
      const [key, values] = line.split("=").map(part => part.trim());
      return [key, blockTools.options("x=" + values.split(",")[0].trim()).options.x];
    }));
    await kinds.bench(page, { ...block, options: { ...block.options, ...first } });
  },
  graph: (page, block) => block.path ? existsSync(join(examples, block.path, "workspace.json")) || existsSync(join(root, "website/make", block.path, "workspace.json"))
    || existsSync(join(folder, "../website")) === false || fault(page, block.line, "an unknown project: " + block.path) : graph(page, block),
  project(page, block) {
    if (!existsSync(join(examples, block.path, "workspace.json"))) return fault(page, block.line, "an unknown project: " + block.path);
    for (const file of files(block.path)) used.add(file);
  },
  panel(page, block) {
    const file = join(examples, block.path, "workspace.json");
    if (!existsSync(file) || !JSON.parse(readFileSync(file, "utf8")).layout?.plate) fault(page, block.line, "a project without a panel: " + block.path);
  },
  js(page, block) { if (block.path) return part(page, block); },
  shader, wgsl: (page, block) => block.path ? shader(page, block) : undefined,
  async repair(page, block) {
    const tries = join(examples, block.path, "tries.json");
    if (!existsSync(tries)) return fault(page, block.line, "an unknown repair: " + block.path);
    for (const name of ["broken.js", "fixed.js"]) used.add(`${block.path}/${name}`);
    JSON.parse(readFileSync(tries, "utf8")).forEach((inputs, i) =>
      states("given", `${label(page, block)}-${i}`, { module: block.path + "/fixed.js", inputs: fed(inputs) }));
  },
  fit(page, block) {
    for (const [i, line] of block.body.entries()) {
      for (const kind of line.split("->"))
        try { Function(...Object.keys(core), "return " + kind)(...Object.values(core)); } catch (error) { fault(page, block.line + i + 1, `${kind.trim()}: ${error.message}`); }
    }
  },
  exports(page, block) {
    if (block.path) return ["types", "ui", "gp", "instruments", "methods", "draw", "p"].includes(block.path) || fault(page, block.line, "an unknown list: " + block.path);
    for (const name of block.body.join(" ").split(/\s+/).filter(Boolean)) {
      if (!headings.has(name) && !rows.has(name)) fault(page, block.line, "no page explains " + name);
      if (page.file !== "reference.md") continue;
      if (counted.has(name)) fault(page, block.line, "lists it twice: " + name);
      counted.add(name);
    }
  },
  json(page, block) {
    let value;
    try { value = JSON.parse(block.body.join("\n")); } catch (error) { return fault(page, block.line, "no JSON: " + error.message); }
    if (!stored.some(file => holds(file, value))) fault(page, block.line, "JSON that stands in no example");
  },
  files() {}, terminal() {}, md() {},
};

for (const page of pages) {
  for (const block of page.blocks) {
    if (!kinds[block.kind]) fault(page, block.line, "an unknown block: " + block.kind);
    else await kinds[block.kind](page, block);
  }
}
async function saved(file, home) {
  const page = "examples/" + file, whole = JSON.parse(readFileSync(join(examples, file), "utf8"));
  const pathOf = kind => kind.startsWith("@gemma/") ? byKind(kind)?.path : kind.includes("#")
    ? join(home, "libraries", ...kind.split("#")) + ".js" : join(home, "nodes", kind + ".js");
  async function meet(kind, { config = {}, inputs = {} }, ways) {
    if (kind.startsWith("@") && !kind.includes("#")) return;
    const path = pathOf(kind);
    if (!path || !existsSync(path)) return void fault(page, 0, "an unknown node: " + kind);
    const def = await load(path), own = { ...def.config, ...def.channel && { [def.channel]: null } }, settings = { ...own, ...config }, shapes = new Proxy({}, { get: () => core.any() });
    const make = spec => typeof spec === "function" ? spec({ config: settings, connected: Object.keys(inputs), shapes }) : spec ?? {};
    const [into, out] = [def.inputs, def.outputs].map(make), group = (ports, key) => ports[key.replace(/\d+$/, "")]?.variadic;
    const has = (ports, key) => key in ports || group(ports, key);
    for (const key of Object.keys(config)) if (!(key in own) && !has(into, key)) fault(page, 0, `${kind} has no setting ${key}`);
    for (const key of [...Object.keys(inputs), ...ways.into]) if (!has(into, key)) fault(page, 0, `${kind} has no input ${key}`);
    for (const key of ways.out) if (!has(out, key)) fault(page, 0, `${kind} has no output ${key}`);
  }
  async function walk(value) {
    if (Object(value) !== value) return;
    if (value.nodes && Array.isArray(value.nodes)) {
      const ends = (side, id) => (value.connections ?? []).filter(wire => wire[side].node === id).map(wire => wire[side].port);
      for (const node of value.nodes) await meet(node.kind, node, { into: ends("to", node.id), out: ends("from", node.id) });
    } else if (typeof value.node === "string" && !value.key && !value.workspace) await meet(value.node, value, { into: [], out: [value.port ?? "value"] });
    for (const [key, item] of Object.entries(value)) if (key !== "connections") await walk(item);
  }
  await walk(whole);
}
for (const file of files()) {
  const home = file.match(/^projects\/[^/]+/)?.[0];
  if (home && file.endsWith(".json") && !file.endsWith("package.json")) await saved(file, join(examples, home));
}
for (const file of files()) if (/^(nodes|steps|shaders|repairs).*\.(js|wgsl)$/.test(file) && !used.has(file)) fault("examples/" + file, 0, "stands on no page");

for (const name of known.core) if (!counted.has(name) && !["types.md", "reference.md"].some(file => at(file).headings.some(heading => heading.name === name))) fault("reference.md", 0, "leaves out " + name);
for (const key of Object.keys(troubles)) if (!met.has(key)) fault("examples/faults.json", 0, "no page shows " + key);

const bare = code => Function("return " + code)();
const plans = bare(text("src/sound.js").match(/const kinds = (\{[^]*?\n  \});/)[1]), told = at("sound.md").prose.map(({ text }) => text);
for (const [kind, { fixed, one, many, numbers }] of Object.entries(plans)) {
  const line = told.find(line => line.startsWith(`| \`"${kind}"\` |`)) ?? "", options = line.split("|")[2] ?? "";
  const given = [...options.matchAll(/`(\w+)`/g)].map(([, name]) => name).sort();
  const takes = [...Object.keys(fixed ?? {}), ...numbers ?? ["levels"], ...one || many ? ["from"] : [], ...kind === "clip" ? ["loop"] : []].sort();
  if (!Bun.deepEquals(given, takes)) fault("sound.md", 0, `gives the sound ${kind} the options ${given.join(", ")} and not ${takes.join(", ")}`);
}
for (const [title, file] of Object.entries({ Shader: "graphics/program", Deform: "scene/deform", "Surface Shader": "scene/shades", Force: "scene/pushes" })) {
  const [, pictures, lists] = text(`libraries/${file}.js`).match(/most(?::| =) \{ pictures: (\d+), lists: (\d+) \}/);
  if (!at("shaders.md").prose.some(({ text }) => text === `| ${title} | ${pictures} | ${lists} |`)) fault("shaders.md", 0, `does not say that ${title} takes ${pictures} pictures and ${lists} lists`);
}
const step = text("ui/instruments.js").match(/function encoder\([^]*?step = ([\d.]+)/)[1];
if (!at("instruments.md").prose.some(({ text }) => text.includes(`${step} when you say nothing`))) fault("instruments.md", 0, "names another step of the encoder than " + step);
for (const [source, file] of Object.entries({ "src/shot.rs": "shots.md", "src/shot/demos.rs": "shots.md", "src/export.rs": "command-line.md", "src/profile.rs": "command-line.md" })) {
  const usage = text(source).match(/USAGE: &str = "([^]*?)";/)[1];
  for (const [option] of usage.matchAll(/--[a-z]+/g)) if (!at(file).prose.some(({ text }) => text.includes(`\`${option}\``))) fault(file, 0, `leaves out ${option} of ${source}`);
}

const letter = read("docs/examples/letter/latest.json"), minerals = read("src/release/minerals.json");
const verified = Bun.spawnSync([process.execPath, join(examples, "letter/verify.js")]).stdout.toString();
if (letter.name !== minerals[letter.version.split(".")[2]]) fault("examples/letter/latest.json", 0, "has another name than its version");
if (!verified.includes("is real") || !text("src/release/update.rs").includes('"{version} {name} {SYSTEM} {size} {sha256}"')) fault("examples/letter", 0, "is not signed as Gemma wants it");

const words = join(folder, "words.json");
if (existsSync(words)) {
  const every = new Set([...headings.keys(), ...rows.keys()]);
  for (const key of Object.keys(JSON.parse(readFileSync(words, "utf8")))) {
    const [file, anchor] = key.split("#"), page = at(file);
    if (!every.has(key) && !(page && (!anchor || page.headings.some(heading => heading.anchor === anchor)))) fault("words.json", 0, "leads nowhere: " + key);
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
  const mine = JSON.parse(readFileSync(join(examples, "nodes/shots.json"), "utf8"));
  for (const [stem, more] of Object.entries(shots[""] ?? {})) mine[stem] = { ...mine[stem], ...more };
  writeFileSync(join(stage, "nodes/shots.json"), JSON.stringify(mine));
  for (const family of families) writeFileSync(join(stage, "libraries", family, "shots.json"), JSON.stringify(shots[family] ?? {}));
  const names = [...Object.keys(mine), ...families.flatMap(family => Object.keys(shots[family] ?? {}).map(stem => `@gemma/${family}#${stem}`))];
  const others = readdirSync(join(examples, "nodes")).filter(name => name.endsWith(".js")).map(name => name.slice(0, -3));
  writeFileSync(join(stage, "names"), [...new Set([...names, ...others])].join("\n") + "\n");
} else {
  for (const line of faults) console.log(line);
  console.log(faults.size ? `${faults.size} faults` : `${pages.length} pages, ${sources.length} examples, no fault`);
  process.exit(faults.size ? 1 : 0);
}
