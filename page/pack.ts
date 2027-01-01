import { deserialize } from "bun:jsc";
import { createHash } from "node:crypto";
import { closeSync, copyFileSync, existsSync, mkdirSync, openSync, readSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, extname, isAbsolute, join, normalize, parse as parsePath, relative, resolve, sep } from "node:path";
import { deflateRawSync, gunzipSync } from "node:zlib";
import type { Table } from "../libraries/core/index.ts";
import { endings, fileAddress, fileName } from "../libraries/core/internal.ts";
import { denied, refusal } from "../src/reach.ts";
import { CORE, found as resolveLibrary, steer } from "../src/resolution.ts";
import type { Answer } from "../src/sound.ts";
import type { Entry as Step } from "../src/types.ts";
import { decoder, type Index, type Track } from "./decoder.ts";
import type { Playback } from "./playback.ts";
import { reader, type File, type Library } from "./reader.ts";
import { bare, type Told } from "./gpu.ts";
import { hushed, type Shader } from "./hushed.ts";
import { lean } from "./lean.ts";
import type { rehearsal } from "./rehearsal.ts";
import { hash, serialize, stored, type Asset, type Entry } from "./shims.ts";
import type { Decode, Scene } from "./world.ts";

interface Still { readonly size: readonly [width: number, height: number]; readonly colors: string; readonly cover?: string | null }
interface Task extends Scene { readonly unavailable?: Table<string>; readonly name: string; readonly root: string; readonly recorded: Table<string>; readonly still?: Still | null }
interface Order { readonly program: string; readonly sources: string; readonly libraries: string; readonly linked: string | null; readonly out: string; readonly prelude: string; readonly files: readonly string[]; readonly scenes: readonly (Task & { readonly kept: readonly (readonly [string, string, number])[] })[] }
interface Plan extends Scene { readonly audio?: Playback; readonly sounds?: Library; readonly folders: Table<readonly Entry[]>; readonly assets: Table<string>; readonly recorded: Table<string>; readonly shaders: Told }
type Options = Partial<Omit<Bun.BuildConfig, "entrypoints">>;

const { program, sources: home, libraries, linked: link, out, prelude, files, scenes: allScenes }: Order = JSON.parse(await Bun.stdin.text());
const browser = !!allScenes[0]?.away;
const { parse }: typeof import("acorn") = await import(Bun.resolveSync("acorn", libraries));
const here = import.meta.dirname, words = prelude.slice(prelude.indexOf("{") + 1, prelude.indexOf("}")).match(/\w+/g) ?? [];
const given = ["globalThis", "self", "SharedArrayBuffer", "Bun", "process", "Buffer", "Atomics", "require"];
const blobs = new Map<string, Buffer>();
const links = new Map<string, readonly string[]>(), workers = new Map<string, readonly string[]>();
const linked = (path: string) => links.get(path) ?? [];
const first = join(here, "first.js");
const hashed = (bytes: string | Uint8Array) => createHash("sha256").update(bytes).digest("hex").slice(0, 10);
const quoted = JSON.stringify;
const script = /\.[cm]?([jt]sx?)$/, loaders = ["js", "jsx", "ts", "tsx"] as const, loaderOf = (path: string) => loaders.find(loader => loader === script.exec(path)?.[1]) ?? "js";

const privateFolders = new Set([homedir(), ...allScenes.map(scene => scene.root)].filter(folder => dirname(folder) !== folder));
const exposed = new Set<string>();
const shipped = (path: string) => path.startsWith(libraries + sep) && !path.includes(sep + "node_modules" + sep);
const project = new Set(files.filter(file => !shipped(file)));
const foreign = new Set([...project].map(file => dirname(file)));
let scanning = project.size > 0;
const trimmable = (path: string) => !scanning && shipped(path) && !project.has(path);
const toolkit = new Set<string>(), emitted = new Set<string>();
const folders: (readonly [name: string, folder: string])[] = [["/gemma/", libraries], ...Array.from(foreign, (folder, i) => [`/project/${i}/`, folder] as const)];
const placed = (file: string) => folders.flatMap(([name, folder]) => {
  const inner = relative(folder, file);
  return isAbsolute(inner) || inner === ".." || inner.startsWith(".." + sep) ? [] : [name + inner.replaceAll("\\", "/")];
})[0] ?? "/other/" + hashed(file) + "/" + basename(file);
const moduleUrl = (file: string) => "file://" + file.split("/").map(encodeURIComponent).join("/");
const found = (url: string) => {
  const [name, folder] = folders.find(([name]) => url.startsWith(name)) ?? [];
  return name && folder && join(folder, url.slice(name.length));
};

const partsIn = (path: string) => path.slice(parsePath(path).root.length).split(sep).filter(Boolean), hidden: string[] = [];
function hides(folder: string) {
  if (!hidden.includes(folder)) hidden.push(folder);
  return `/folder-${hidden.indexOf(folder) + 1}${"/-".repeat(partsIn(folder).length)}`;
}
const shownIn = (text: string) => text.replace(/\/folder-(\d+)((?:\/-)*)/g, (_, number: string, ups: string) => {
  const folder = hidden[Number(number) - 1];
  if (!folder) return _;
  return parsePath(folder).root + partsIn(folder).slice(0, ups.length / 2).join(sep);
});
function masked(address: string, root: string, folder: boolean) {
  if (!address) return address;
  const path = fileName(address);
  if (!isAbsolute(path) && !path.startsWith("../") && !path.startsWith(".." + sep)) return address;
  const full = resolve(root, path);
  return folder ? fileAddress(hides(full), path.endsWith("/")) : fileAddress(hides(dirname(full)) + "/" + basename(full));
}

const readied = (core?: boolean, flat?: boolean): Bun.BunPlugin => ({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, external: true }));
    build.onResolve({ filter: /^webgpu$/ }, () => ({ path: "webgpu", namespace: "made" }));
    if (!core) build.onResolve({ filter: CORE }, ({ path }) => ({ path, external: true }));
    if (core && !browser) build.onResolve({ filter: /^\.\/cards\.ts$/ }, ({ importer }) => importer === join(home, "factories.ts") ? { path: join(here, "cards.ts") } : undefined);
    build.onResolve({ filter: /^(?:@gemma\/|\.{1,2}\/)/ }, ({ path, importer }) => {
      if (!trimmable(importer)) return;
      const file = resolveLibrary(path, dirname(importer), { libraries, linked: link });
      return { path: file, sideEffects: !trimmable(file) };
    });
    steer(build, () => ({ libraries, linked: link }));
    build.onLoad({ filter: /./, namespace: "made" }, () => ({ loader: "js", contents: `export { globals, create } from "node:webgpu";` }));
    build.onLoad({ filter: script }, ({ path }) => {
      if (normalize(path) === first) return;
      let text = readFileSync(path, "utf8");
      if (text.includes("gemma.connect")) {
        const urls = text.matchAll(/\bnew\s+URL\s*\(\s*(["'`])(\.[^"'\r\n`]+\.[cm]?[jt]s)\1\s*,\s*import\.meta\.url\s*,?\s*\)/g);
        workers.set(path, [...urls].map(([, , file]) => file));
      }
      if (foreign.has(dirname(path))) text = hushed(text);
      const loader = loaderOf(path);
      if (trimmable(path)) {
        if (flat && path === source("mesh-worker"))
          text = new Bun.Transpiler({ loader, target: "browser", exports: { eliminate: ["drawMeshes"] } }).transformSync(text) + "\nexport const drawMeshes = undefined;";
        if (!browser && /\bexport\s+default\s+class\b/.test(text)) {
          const js = new Bun.Transpiler({ loader, target: "browser" }).transformSync(text);
          text = lean(js, parse);
        }
      }
      if (!shipped(path) && !core && /\bgp\b|@gemma\/ui|gemma\.ui/.test(text)) toolkit.add(path);
      if (/\bimport\s*\.\s*meta\b|\b__(?:dirname|filename)\b/.test(text)) {
        const file = placed(path), name = quoted(file), dir = quoted(dirname(file)), url = quoted(moduleUrl(file));
        const define = { "import.meta.url": url, "import.meta.path": name, "import.meta.filename": name, "import.meta.dir": dir, "import.meta.dirname": dir, __filename: name, __dirname: dir };
        text = new Bun.Transpiler({ loader, target: "browser", define }).transformSync(text);
      }
      if (path.split(sep).includes("node_modules")) text = text.replace(/\w+\.toByteArray\("(AGFz[\w+/=]+)"\)/g, (_, code: string) => {
        const bytes = Buffer.from(code, "base64"), url = `/made/${hashed(bytes)}.wasm`;
        blobs.set(url, bytes);
        return `require("node:fs").readFileSync(${quoted(url)})`;
      });
      for (const folder of privateFolders) if (text.includes(quoted(folder).slice(1, -1))) exposed.add(path);
      return { contents: text, loader };
    });
    build.onLoad({ filter: /\.wgsl$/ }, ({ path, loader }) => ({ contents: bare(readFileSync(path, "utf8")), loader }));
  },
});

type Locations = { sources: string[]; mappings: string };
async function bundled(entry: string, plugins: Bun.BunPlugin[], options: Options, locations?: Locations) {
  const { outputs, metafile } = await Bun.build({ entrypoints: [first], files: { [first]: entry }, plugins, target: "browser", minify: true, sourcemap: locations ? "external" : "none", ...options });
  if (locations) {
    const { sources, mappings } = await outputs.find(file => file.kind === "sourcemap")!.json() as Locations;
    locations.sources = sources.map(path => basename(path));
    locations.mappings = ";;" + mappings;
  }
  if (metafile) {
    emitted.clear();
    for (const output of Object.values(metafile.outputs)) for (const [file, part] of Object.entries(output.inputs))
      if (part.bytesInOutput) emitted.add(resolve(file));
    for (const [file, { imports }] of Object.entries(metafile.inputs))
      links.set(resolve(file), imports.filter(item => !item.external && script.test(item.path)).map(item => resolve(item.path)));
  }
  return outputs[0].text();
}

const own = (text: string, more: readonly string[] = []) => `function (${[...given, ...more].join(", ")}) { const { performance, Date } = globalThis, module = { exports: {} }, exports = module.exports;\n(() => {\n${text}\n})();\nreturn module.exports; }`;
const factory = async (entry: string, { core, flat, more, metafile, locations }: { readonly locations?: Locations; readonly metafile?: boolean; readonly core?: boolean; readonly flat?: boolean; readonly more?: readonly string[] } = {}) => own(await bundled(entry, [readied(core, flat)], { format: "cjs", metafile }, locations), more);
const from = (name: string, file: string) => `export { default as ${name} } from ${quoted(join(home, file))};\n`;

const core = {
  shared: await factory(from("clock", "clock.ts") + from("telling", "telling.ts")),
  engine: "",
};
const graphics = ["pass", "resize"], source = (name: string) => join(libraries, "graphics", name + ".ts");
let installed: string | undefined;
const seen = new Map<bigint, readonly [names: readonly string[], text: string]>(), made = () => `export const ${Object.entries(core).map(([name, text]) => `${name} = ${text}`).join(",\n")};
export const words = ${quoted(words)};`;
function helpersOf(scenes: readonly Task[]) {
  const used = scenes.flatMap(({ kinds, live: [, entries], recorded }) => entries.filter(({ id }) => !recorded[id]).map(({ kind }) => files[kinds[kind]]));
  const active = new Set([...used, ...graphics.map(source)]), helpers = new Map<string, string>();
  for (const path of active) {
    for (const next of linked(path)) active.add(next);
    if (!emitted.has(path)) continue;
    for (const file of workers.get(path) ?? []) helpers.set(new URL(file, moduleUrl(placed(path))).pathname, resolve(dirname(path), file));
  }
  return helpers;
}
async function partsOf(scenes: readonly Task[]) {
  const chosen = new Set(scenes.flatMap(scene => Object.values(scene.kinds)));
  const locations = browser ? { sources: [], mappings: "" } : undefined;
  const nodes = await factory(graphics.map(name => `import * as ${name} from ${quoted(source(name))};\n`).join("") +
    files.map((file, i) => !chosen.has(i) ? "" : `import kind${i} from ${quoted(file)};\n`).join("") +
    `export const graphics = { "pass.ts": { awake: pass.awake, building: pass.building, hang: pass.hang, pictureOf: pass.pictureOf, rest: pass.rest, budget: pass.budget }, "resize.ts": { whole: resize.whole } }, kinds = [${files.map((_, i) => chosen.has(i) ? "kind" + i : "undefined")}];`, { more: words, metafile: true, locations });
  const ui = browser || [...toolkit].some(path => emitted.has(path)) || /\.gp\b(?!\.(?:roundUp|blend|trail|point|round|oval|hex|fade)\b)|gemma\.ui/.test(nodes) ? "ui.ts" : "marks.ts";
  if (installed !== ui && installed !== "ui.ts") {
    core.engine = await factory(["factories", "nodes", "lists"].map(name => from(name, name + ".ts")).join("") + from("ui", ui) + `export * as core from "@gemma/core";`, { core: true });
    installed = ui;
  }
  const threads: string[] = [];
  for (const [place, file] of helpersOf(scenes)) {
    const flat = file === source("pass-worker") && !emitted.has(source("mesh-job"));
    const text = await factory(`import ${quoted(file)};`, { flat });
    threads.push(`${quoted(place)}: ["${hashed(text)}", ${text}]`);
  }
  for (const path of blobs.keys()) if (!nodes.includes(path) && !threads.some(text => text.includes(path))) blobs.delete(path);

  return () => `export const nodes = ${nodes};
  ${locations ? "export const locations = " + quoted(locations) + ";" : ""}
  export const helpers = { ${threads.join(",\n")} };
  export const woven = { ${[...seen].map(([key, [names, text]]) => `"${key}": function (${names}) { ${text} }`).join(",\n")} };`;
}
const local: Bun.BunPlugin = { name: "local", setup(build) { build.onResolve({ filter: /^node:/ }, ({ path }) => ({ path, external: true })); } };
const packed: Bun.BunPlugin = { name: "parts", setup(build) {
  build.onResolve({ filter: /^gemma:parts$/ }, () => ({ path: "parts", namespace: "made" }));
  build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, namespace: "far" }));
  build.onLoad({ filter: /./, namespace: "far" }, () => ({ contents: `throw new Error("A web page can't use the programs of a computer.");`, loader: "js" }));
  build.onLoad({ filter: /./, namespace: "made" }, () => ({ contents: made(), loader: "js" }));
} };

function realOf(path: string, root: string) {
  const whole = shownIn(path);
  return [found(path), whole === path ? join(root, path) : whole].find(file => file && existsSync(file));
}
function asset(path: string, root: string, whole?: boolean): Buffer | readonly Entry[] | null {
  const blob = blobs.get(path);
  if (blob) return blob;
  const file = realOf(path, root);
  if (!file) return null;
  if (!statSync(file).isDirectory()) return readFileSync(file);
  return whole ? readdirSync(file, { withFileTypes: true }).filter(({ name }) => !name.startsWith(".")).map((entry): Entry => [entry.name, statSync(join(file, entry.name), { throwIfNoEntry: false })?.isDirectory() ?? false]) : [];
}
async function decode(...[bytes, maxPixels]: Parameters<Decode>) {
  const { width, height } = await new Bun.Image(bytes, { maxPixels }).metadata();
  return { width, height, data: new Uint8Array(4 * width * height) };
}
async function prepare(parts: () => string) {
  const trial = join(here, `.${hashed(parts())}.mjs`);
  writeFileSync(trial, await bundled(`import { rehearsal } from ${quoted(join(here, "rehearsal.ts"))};
${parts()}
export const rehearse = rehearsal({ nodes, helpers });`, [local, packed], { format: "esm" }));
  const { rehearse }: { readonly rehearse: ReturnType<typeof rehearsal> } = await import(trial);
  rmSync(trial);
  return rehearse;
}

const written = new Map<string, string | Uint8Array>(), faults: Record<string, readonly (readonly [node: string, said: string])[]> = {}, lacks: typeof faults = {}, plains: Record<string, Told> = {}, broken: Record<string, string> = {}, unfit: string[] = [], tooMany = "This graphics card takes only";
const under = (path: string, folder: string) => path.startsWith(folder.endsWith(sep) ? folder : folder + sep);
const kept = (name: string, bytes: string | Uint8Array) => {
  const end = extname(name), file = `${basename(name, end)}-${hashed(bytes)}${end}`;
  written.set(file, bytes);
  return file;
};
const bundle = (entry: string, plugins: Bun.BunPlugin[]) => bundled(entry, plugins, { format: "esm" });
const scripts = new Map<string, Promise<string>>();
function scriptFor(name: string) {
  let built = scripts.get(name);
  if (!built) scripts.set(name, built = bundle(`export * from ${quoted(join(here, name + ".ts"))};`, []).then(code => kept(name + ".js", code)));
  return built;
}

const decoders = new Map<string, { module: WebAssembly.Module; bytes: Buffer }>();
const recordings = new Map<string, string | File>();
const copies = new Map<string, string>();
function indexed(file: string) {
  const known = recordings.get(file);
  if (known) return known;
  const reply = Bun.spawnSync([program, "sound-file", "--index", file]);
  const index: Index & { error?: string } = JSON.parse(reply.stdout.toString());
  if (index.error) {
    recordings.set(file, index.error);
    return index.error;
  }
  const { decoder: kind } = index;
  let part = decoders.get(kind);
  if (!part) {
    const bytes = readFileSync(join(here, kind + ".bin"));
    decoders.set(kind, part = { module: new WebAssembly.Module(gunzipSync(bytes)), bytes });
  }
  const track = { ...index, size: statSync(file).size, file };
  const read = decoder(part.module, track, (at, into) => {
    const fd = openSync(file, "r");
    try {
      if (readSync(fd, into, 0, into.length, at) !== into.length) throw new Error("The sound changed during the export");
    } finally { closeSync(fd); }
  });
  const made: File = { track, window(pick, give) {
    const index = pick();
    if (index === undefined) return;
    let answer: Answer;
    try { answer = { samples: read(index) }; } catch (error) { answer = { error: error instanceof Error ? error.message : String(error) }; }
    give(answer);
  } };
  recordings.set(file, made);
  return made;
}
function copy(file: string) {
  let name = copies.get(file);
  if (name) return name;
  const fd = openSync(file, "r"), bytes = Buffer.allocUnsafe(1024 * 1024), hash = createHash("sha256");
  try {
    for (let n; (n = readSync(fd, bytes)) > 0;) hash.update(bytes.subarray(0, n));
  } finally { closeSync(fd); }
  const end = extname(file);
  name = `${basename(file, end)}-${hash.digest("hex").slice(0, 10)}${end}`;
  copies.set(file, name);
  return name;
}
function trackOf(root: string, tracks?: Record<string, Track | string>) {
  return (path: string) => {
    const file = realOf(path, root), sound = file ? indexed(file) : "The sound file could not be found";
    if (typeof sound === "string") {
      if (tracks) tracks[path] = sound;
      throw new Error(sound);
    }
    if (tracks && !Object.hasOwn(tracks, path)) {
      const { decoder: name } = sound.track;
      tracks[path] = { ...sound.track, file: copy(sound.track.file), decoder: kept(name + ".bin", decoders.get(name)!.bytes) };
    }
    return sound;
  };
}

function sounds(root: string, tracks?: Record<string, Track | string>) {
  return reader(trackOf(root, tracks)).sound;
}

function children(step: Step) {
  return Object.values(step.interface.slots ?? {}).flatMap(view =>
    view.items.flatMap(({ node }) => step.enclosed?.[node]?.members ?? [node]));
}

function woven<F extends Function>(names: readonly string[], text: string) {
  seen.set(hash(text), [names, text]);
  return new Function(...names, text) as F;
}
function drawn({ size: [width, height], colors, cover }: Still) {
  const layer = (file: string, more = "") => `<image width="${width}" height="${height}"${more} href="data:image/jpeg;base64,${readFileSync(file, "base64")}"/>`;
  const inside = cover ? `<mask id="a" maskUnits="userSpaceOnUse">${layer(cover)}</mask>${layer(colors, ' mask="url(#a)"')}` : layer(colors);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${inside}</svg>`;
}
const shader = (text: string) => bare(text).replace(/(?<=^|[;}])([ \t]*)name[ \t]+[^\s!-/:-@[-`{-~][^;\n]*;/gm, "$1").replace(/(?<=^|[;}])([ \t]*(?:input|output)[ \t]+[^\s!%&(*-/:->[^|~][^;"\n]*?)[ \t]*,[ \t]*"[^"\n]*"([ \t]*;)/gm, "$1$2");
function slot(config: Table<unknown>, key: string, at: string, change?: (text: string) => string) {
  for (const field of at.split("/").slice(1)) {
    const value = config[key];
    if (!value || typeof value !== "object") return;
    config = value as Table<unknown>;
    key = field.replaceAll("~1", "/").replaceAll("~0", "~");
  }
  const text = config[key];
  if (typeof text !== "string") return;
  if (change) Reflect.set(config, key, change(text));
  return text;
}
function leanest({ title: ___, sourceGroups: ____, interface: { labels: { inputs: labels }, words: _, refused: __, wgsl, config, locals, ...spec }, ...step }: Step, root: string): Step {
  for (const { key, at, role } of spec.files ?? []) slot(config, key, at, text => masked(text, root, role === "folder"));
  for (const [key, at] of wgsl ?? []) slot(config, key, at, shader);
  const saved = (fields?: Table<unknown>) => fields && Object.fromEntries(Object.keys(fields).map(key => [key, Object.hasOwn(config, key) ? config[key] : fields[key]]));
  return { ...step, interface: { ...spec, config, args: saved(spec.args), values: saved(spec.values), locals: saved(locals), labels: { inputs: labels } } };
}
const nameless = ({ interface: { files: _, speakers: __, labels, ...spec }, ...step }: Step): Step => ({ ...step, interface: { ...spec, labels: { inputs: Object.fromEntries(Object.keys(labels.inputs).map(port => [port, port])) } } });
const tight = (text: string) => text.replace(/\\n|\s/g, "");
function isOpen(kind: number, seen: string) {
  const file = files[kind];
  return foreign.has(dirname(file)) && [file, ...linked(file)].some(file => {
    const code = readFileSync(file, "utf8"), shaders: Shader[] = [], fixed = new Set([...code.matchAll(/^(?:export )?(?:const|import) .*$/gm)].flatMap(([line]) => [...line.matchAll(/\b(\w+)(?= =|[ ,}])/g)].map(([name]) => name)));
    hushed(code, shader => shaders.push(shader));
    return foreign.has(dirname(file)) && shaders.some(({ texts, inner }) => inner.some(text => /[^\w.$\s+*/-]/.test(text) || [...text.matchAll(/(?<![\w.])[a-zA-Z_$]\w*/g)].some(([name]) => !fixed.has(name)))
      || texts.some(text => text.split(/\n|\\n/).some(line => !/^\s*(?:name|input|output)\b/.test(line) && !seen.includes(tight(line)))));
  });
}

const told = (from: Table<string>, wanted: (said: string) => boolean = () => true) => Object.entries(from).filter(([, said]) => wanted(said)).map(([node, said]) => [node, shownIn(said.split("\n    at ")[0])] as const);
const list = new Intl.ListFormat("en");
const scenes: (Task & { readonly cache: Map<string, Uint8Array> })[] = [], follow = await prepare(await partsOf(allScenes));
for (const file of project) for (const dependency of linked(file)) project.add(dependency);
scanning = false;
for (const { kept: chosen, ...task } of allScenes) {
  const { root, kinds, recorded, shown, live: [ids, entries, hz] } = task;
  const cache = new Map<string, Uint8Array>();
  for (const [name, file] of chosen) cache.set(stored(name), serialize(deserialize(readFileSync(file))));
  const all = entries.map(step => leanest(step, root));
  const roots = new Set(browser ? ids : [shown[0]]), sources = new Map<string, Set<string>>();
  const using = (id: string, sender?: string) => {
    if (sender === undefined) return roots.add(id);
    if (!sources.has(id)) sources.set(id, new Set());
    sources.get(id)!.add(sender);
  };
  const trial: Scene = { ...task, live: [ids, all, hz] };
  const takes = Object.fromEntries(Object.entries(recorded).map(([id, file]) => [id, new Uint8Array(readFileSync(file))]));
  const { faults: trialFaults, devices, draws } = await follow((path, whole) => {
    if (cache.has(path)) return cache.get(path);
    const bytes = asset(path, root, whole);
    return Buffer.isBuffer(bytes) ? bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) : bytes;
  }, woven, decode, trial, takes, sounds(root), using);
  if (!browser && draws === false) unfit.push(task.name);
  const nodes = new Map(all.map(step => [step.id, step]));
  for (const step of all) for (const child of children(step)) {
    using(step.id, child);
    using(child, step.id);
  }
  for (const id of roots) {
    for (const source of Object.values(nodes.get(id)?.sources ?? {})) roots.add(source.node);
    for (const sender of sources.get(id) ?? []) roots.add(sender);
  }
  const skipped = all.filter(({ id, kind, interface: spec }) => !roots.has(id) && foreign.has(dirname(files[kinds[kind]])) && !Object.keys(spec.outputs).length);
  const unavailable = [...devices].filter(([id, kinds]) => roots.has(id) || kinds.has("server:")).map(([id, kinds]) => [id, refusal(kinds)] as const);
  if (browser) unavailable.push(...told(trialFaults, said => Object.values(denied).some(reason => said.includes(reason))));
  const used = all.filter(({ id }) => roots.has(id));
  faults[task.name] = [...unavailable, ...told(trialFaults).filter(([id]) => !roots.has(id)), ...skipped.map(({ id }) => [id, "The page leaves this node out. It has no outputs and sent no sound in the trial run. Use a Speaker to include sound."] as const)];
  const included = Object.fromEntries(used.map(({ kind }) => [kind, kinds[kind]]));
  const signatures = Object.fromEntries(Object.entries(task.signatures).filter(([kind]) => Object.hasOwn(included, kind)));
  scenes.push({ ...task, unavailable: browser ? Object.fromEntries(unavailable) : undefined, cache, kinds: included, signatures, live: [ids.filter(id => roots.has(id)), used, hz], recorded: Object.fromEntries(Object.entries(recorded).filter(([id]) => roots.has(id))) });
}

async function planned({ name, root, recorded, still, cache, ...scene }: typeof scenes[number], rehearse: typeof follow): Promise<Plan> {
  const assets: Record<string, string> = {}, folders: Record<string, readonly Entry[]> = {}, takes = Object.fromEntries(Object.entries(recorded).map(([id, file]) => [id, new Uint8Array(readFileSync(file))]));
  const look = (path: string, whole?: boolean): ReturnType<Asset> => {
    const saved = cache.get(path);
    if (saved) {
      assets[path] ??= kept("kept.bin", saved);
      return saved;
    }
    const bytes = asset(path, root, whole);
    if (bytes && !Buffer.isBuffer(bytes)) {
      if (whole) folders[path] = bytes;
      return bytes;
    }
    if (bytes) assets[path] ??= kept(path.startsWith("/made/") ? "part.wasm" : basename(path), extname(path) === ".wgsl" ? bare(bytes.toString()) : bytes);
    return bytes && bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  };
  const [ids, steps, hz] = scene.live;
  const tracks: Record<string, Track | string> = Object.create(null);
  const { release, audible, faults: found, shaders, plain, broke, lacks: missed, codes, reads } = await rehearse(look, woven, decode, scene, takes, sounds(root, tracks));
  if (release) written.set("release.bin", release);
  const held = new Set(steps.flatMap(children)), cards = new Map(steps.map(step => [step.id, step]));
  const track = trackOf(root, tracks);
  for (const id of held) {
    const step = cards.get(id);
    if (!step) continue;
    for (const source of Object.values(step.sources)) held.add(source.node);
    for (const { key, at, role, fed, endings: allowed } of step.interface.files ?? []) {
      if (fed || role === "folder" || role === "target") continue;
      const address = slot(step.interface.config, key, at);
      if (!address || /^(?!file:)[a-z]{2,}:/i.test(address)) continue;
      const path = normalize(fileName(address)).replaceAll("\\", "/");
      if (Object.hasOwn(assets, path) || Object.hasOwn(tracks, path)) continue;
      if (allowed.includes("wav") && endings.Sounds.includes(extname(path).slice(1).toLowerCase())) {
        try { track(path); } catch {}
      } else look(path);
    }
  }
  const custom = steps.some(({ kind }) => foreign.has(dirname(files[scene.kinds[kind]])));
  const audio = audible || custom ? { deferred: !audible, player: await scriptFor("playback"), worklet: await scriptFor("worklet") } : undefined;
  const library = browser || Object.keys(tracks).length ? { tracks, reader: await scriptFor("reader"), worker: await scriptFor("files") } : undefined;
  const address = (path: string) => path.replace(/^\/at\/\d+\/(?=folder-\d)/, "/").replace(/^\/at\/\d+\//, "");
  const real = (path: string) => realOf(path.replace(/^\/at\/\d+(?=\/)/, ""), root), used = new Set<string>(), spare = new Set<string>();
  const computed = steps.flatMap(({ id, interface: { config, files } }) => {
    const paths = reads.get(id);
    if (!paths) return [];
    const chosen = new Set(files?.map(({ key, at }) => fileName(slot(config, key, at) ?? "")));
    const names = [...paths].filter(path => {
      const file = address(path);
      return (Object.hasOwn(assets, file) || Object.hasOwn(tracks, file)) && !chosen.has(path);
    });
    if (!names.length) return [];
    const seen = list.format(names.map(path => `“${shownIn(path)}”`));
    return [[id, `The trial run read ${seen}, so choose any other files in this node’s file arguments to include them in the export.`] as const];
  });
  const use = (path = "") => { for (let at = path; at && !used.has(at); at = dirname(at)) used.add(at); };
  for (const path of [...Object.keys(assets), ...Object.keys(tracks)]) use(real(path));
  for (const [path, entries] of Object.entries(folders)) {
    const own = real(path) ?? "", kept = entries.filter(([name]) => used.has(join(own, name)));
    folders[path] = kept;
    if (kept.length < entries.length) spare.add(own);
  }
  for (const path of Object.keys(folders)) if (!folders[path].length && !used.has(real(path) ?? "") && Object.keys(folders).some(other => other !== path && under(real(path) ?? "", real(other) ?? ""))) delete folders[path];
  const whole = tight([...codes].map(bare).join("\n")), open = told(missed, said => said.includes(tooMany)).length ? [] : steps.filter(({ kind }) => isOpen(scene.kinds[kind], whole)).map(({ id }) => [id, "Browsers without WebGPU know only the shaders that this node used in a trial run"] as const);
  const notes = steps.filter(({ kind, interface: spec }) => spare.size && foreign.has(dirname(files[scene.kinds[kind]])) && spec.files?.some(slot => slot.role === "folder")).map(({ id }) => [id, "The page holds only the files that this node used in a trial run, and no other names from the folder"] as const);
  const personal = steps.filter(({ kind }) => {
    const file = files[scene.kinds[kind]];
    return exposed.has(file) || linked(file).some(path => exposed.has(path));
  }).map(({ id }) => [id, "The code includes a folder name from this computer. Anyone with the page can read it."] as const);
  faults[name] = [...faults[name], ...told(found), ...computed, ...notes, ...open, ...personal];
  lacks[name] = told(missed, said => said.includes(tooMany));
  plains[name] = browser ? { ...plain, codes: [...new Set([...plain.codes, ...shaders.codes])] } : plain;
  if (broke) broken[name] = shownIn(broke);
  for (const path of blobs.keys()) look(path);
  const recordings = Object.fromEntries(Object.entries(takes).map(([id, bytes]) => [id, kept("recorded.bin", deflateRawSync(bytes, { level: 9 }))]));
  if (still) written.set(name + ".svg", drawn(still));
  const versions = browser ? Object.fromEntries(Object.entries(scene.kinds).map(([kind, index]) => {
    const parts = new Set([files[index]]), hash = createHash("sha256");
    for (const path of parts) {
      hash.update(readFileSync(path));
      for (const next of linked(path)) parts.add(next);
    }
    return [kind, hash.digest("hex").slice(0, 16)];
  })) : undefined;
  return { ...scene, versions, audio, sounds: library, live: [ids, steps.map(nameless), hz], folders, assets, recorded: recordings, shaders };
}

const gl = { engine: kept("webgl.js", await bundle(`export * from ${quoted(join(here, "webgl.ts"))};`, [])), words: "$words" };
const plans = new Map<string, Plan & { nodes: string }>();
const groups = Map.groupBy(scenes, scene => quoted([...helpersOf([scene]).keys()].sort()));
if (installed === "ui.ts") installed = undefined;
for (const group of groups.values()) {
  seen.clear();
  blobs.clear();
  const needed = await partsOf(group), rehearse = await prepare(needed);
  const ready = new Map<string, Plan>();
  for (const scene of group) ready.set(scene.name, await planned(scene, rehearse));
  const nodes = kept("nodes.js", browser ? needed() : await bundle(needed(), [packed]));
  for (const [name, plan] of ready) plans.set(name, { ...plan, nodes });
}
const engine = kept("engine.js", await bundle(`import ${quoted(join(here, "worker.ts"))};`, [packed]));
for (const [name, plan] of plans) written.set(name + ".json", quoted({ engine, gl, ...plan }));
const guide = await bundle(`import ${quoted(join(here, browser ? "browser.ts" : "gemma.ts"))};`, []);
written.set("gemma.js", `"Gemma ${hashed(guide)}";\n${guide}`);

mkdirSync(out, { recursive: true });
for (const [file, bytes] of written) writeFileSync(join(out, file), bytes);
const sizes = [...written].map(([file, bytes]) => [file, Buffer.byteLength(bytes)]);
for (const [file, name] of copies) if (!written.has(name)) {
  copyFileSync(file, join(out, name));
  sizes.push([name, statSync(file).size]);
  written.set(name, "");
}
process.stdout.write(quoted({ sizes, faults, lacks, plains, broken, unfit }) + "\n", () => process.exit());
