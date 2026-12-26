import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { deflateRawSync } from "node:zlib";
import type { Table } from "../libraries/core/index.ts";
import { library, LIBRARY } from "../src/resolution.ts";
import type { Entry as Step, FileSlot } from "../src/types.ts";
import { bare, type Told } from "./gpu.ts";
import { hushed, type Shader } from "./hushed.ts";
import type { rehearsal } from "./rehearsal.ts";
import { hash, type Asset, type Entry } from "./shims.ts";
import type { Decode, Scene, World } from "./world.ts";

interface Still { readonly size: readonly [width: number, height: number]; readonly colors: string; readonly cover?: string | null }
interface Task extends Scene { readonly name: string; readonly root: string; readonly needed: readonly string[]; readonly recorded: Table<string>; readonly still?: Still | null }
interface Order { readonly sources: string; readonly libraries: string; readonly linked?: string | null; readonly out: string; readonly prelude: string; readonly files: readonly string[]; readonly scenes: readonly Task[] }
interface Plan extends Scene { readonly folders: Table<readonly Entry[]>; readonly assets: Table<string>; readonly recorded: Table<string>; readonly shaders: Told }
type Options = Partial<Omit<Bun.BuildConfig, "entrypoints">>;

const { sources: home, libraries, linked: link, out, prelude, files, scenes }: Order = JSON.parse(await Bun.stdin.text());
const { neighbors }: typeof import("../libraries/scene/model-sources.ts") = await import(join(libraries, "scene/model-sources.ts"));
const here = import.meta.dirname, words = prelude.slice(prelude.indexOf("{") + 1, prelude.indexOf("}")).match(/\w+/g) ?? [];
const given = ["globalThis", "self", "SharedArrayBuffer", "Bun", "process", "Buffer", "Atomics", "require"];
const blobs = new Map<string, Buffer>(), rooms = new Map<string, string>();
const links = new Map<string, readonly string[]>(), workers = new Map<string, readonly string[]>();
const scripts = new Map<string, string>();
const linked = (path: string) => links.get(path) ?? [];
const first = join(here, "first.js");
const hashed = (bytes: string | Uint8Array) => createHash("sha256").update(bytes).digest("hex").slice(0, 10);
const quoted = JSON.stringify;
const script = /\.[cm]?([jt]sx?)$/, loaders = ["js", "jsx", "ts", "tsx"] as const, loaderOf = (path: string) => loaders.find(loader => loader === script.exec(path)?.[1]) ?? "js";

const foreign = new Set(files.filter(file => relative(libraries, file).startsWith("..")).map(file => dirname(file)));
const folders: (readonly [name: string, folder: string])[] = [["/gemma/", libraries], ...Array.from(foreign, (folder, i) => [`/project/${i}/`, folder] as const)];
const placed = (file: string) => folders.flatMap(([name, folder]) => {
  const inner = relative(folder, file);
  return inner.startsWith("..") ? [] : [name + inner.replaceAll("\\", "/")];
})[0] ?? "/other/" + hashed(file) + "/" + basename(file);
const found = (url: string) => {
  const [name, folder] = folders.find(([name]) => url.startsWith(name)) ?? [];
  return name && folder && join(folder, url.slice(name.length));
};

const partsIn = (path: string) => path.split(sep).filter(Boolean), hidden: string[] = [];
function hides(folder: string) {
  if (!hidden.includes(folder)) hidden.push(folder);
  return `/folder-${hidden.indexOf(folder) + 1}${"/-".repeat(partsIn(folder).length)}`;
}
const shownIn = (text: string) => text.replace(/\/folder-(\d+)((?:\/-)*)/g, (_, number: string, ups: string) => {
  const folder = hidden[Number(number) - 1];
  return (folder.startsWith(sep) ? sep : "") + partsIn(folder).slice(0, ups.length / 2).join(sep);
});
const isPlace = (path: string) => {
  if (!isAbsolute(path) || /^\/(?:\/|(?:made|gemma|project|other|at|folder-\d+)\/)/.test(path)) return false;
  const [first, ...rest] = partsIn(path);
  return rest.length > 0 && (existsSync(path) || rest.length > 1 && existsSync(resolve(sep, first)));
};
const placeOf = (path: string) => (existsSync(path) ? statSync(path).isDirectory() : !extname(path)) ? hides(resolve(path)) : hides(dirname(resolve(path))) + "/" + basename(path);
const owner = new RegExp(homedir().replace(/[^\w/]/g, "\\$&") + "(?![\\w-])", "g"), housed = (text: string, as: string) => partsIn(homedir()).length ? text.replace(owner, () => as) : text;
const masked = (text: string, root: string) => text.split("\n").map(line => {
  const [, web, plain] = /^\s*(file:\/\/)?([^]*?)\s*$/i.exec(line) ?? [], path = web ? decodeURIComponent(plain) : plain;
  const place = path.startsWith("../") && existsSync(join(root, path)) ? join(root, path) : path;
  return isPlace(place) ? placeOf(place) : housed(line, "~");
}).join("\n");

const readied = (core?: boolean): Bun.BunPlugin => ({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, external: true }));
    build.onResolve({ filter: /^webgpu$/ }, () => ({ path: "webgpu", namespace: "made" }));
    build.onResolve({ filter: /^@gemma\/core$/ }, ({ path }) => core ? { path: join(libraries, "core", "index.ts") } : { path, external: true });
    build.onResolve({ filter: LIBRARY }, ({ path, importer }) => ({ path: library(path, dirname(importer), libraries, link === libraries ? null : link) }));
    build.onLoad({ filter: /./, namespace: "made" }, () => ({ loader: "js", contents: `export { globals, create } from "node:webgpu";` }));
    build.onLoad({ filter: script }, ({ path }) => {
      if (path === first) return;
      let text = readFileSync(path, "utf8");
      if (text.includes("gemma.connect")) {
        const urls = text.matchAll(/\bnew\s+URL\s*\(\s*(["'`])(\.[^"'\r\n`]+\.[cm]?[jt]s)\1\s*,\s*import\.meta\.url\s*,?\s*\)/g);
        workers.set(path, [...urls].map(([, , file]) => file));
      }
      const place = placed(path);
      rooms.set(dirname(path), dirname(place));
      if (foreign.has(dirname(path))) text = hushed(text);
      if (!core) scripts.set(path, text);
      text = text.replaceAll("import.meta.url", quoted("file://" + place)).replace(/\w+\.toByteArray\("(AGFz[\w+/=]+)"\)/g, (_, code: string) => {
        const bytes = Buffer.from(code, "base64"), url = `/made/${hashed(bytes)}.wasm`;
        blobs.set(url, bytes);
        return `require("node:fs").readFileSync(${quoted(url)})`;
      });
      return { contents: text, loader: loaderOf(path) };
    });
    build.onLoad({ filter: /\.wgsl$/ }, ({ path, loader }) => ({ contents: bare(readFileSync(path, "utf8")), loader }));
  },
});

async function bundled(entry: string, plugins: Bun.BunPlugin[], options: Options) {
  const { outputs, metafile } = await Bun.build({ entrypoints: [first], files: { [first]: entry }, plugins, target: "browser", minify: true, ...options });
  if (metafile) for (const [file, { imports }] of Object.entries(metafile.inputs))
    links.set(resolve(file), imports.filter(item => !item.external && script.test(item.path)).map(item => resolve(item.path)));
  return outputs[0].text();
}

const own = (text: string, more: readonly string[] = []) => `function (${[...given, ...more].join(", ")}) { const module = { exports: {} }, exports = module.exports;\n(() => {\n${text}\n})();\nreturn module.exports; }`;
const unnamed = (text: string) => housed([...rooms].filter(([room]) => dirname(room) !== room).sort(([a], [b]) => b.length - a.length)
  .reduce((text, [room, place]) => text.replaceAll(quoted(room), quoted(place)).replaceAll(quoted(room + sep).slice(0, -1), quoted(place + "/").slice(0, -1)), text)
  .replace(/"(\/[^"\\\n]+)(?=")/g, (whole, path: string) => isPlace(path) ? quoted(placeOf(path)).slice(0, -1) : whole), hides(homedir()));
const factory = async (entry: string, { core, more, metafile }: { readonly metafile?: boolean; readonly core?: boolean; readonly more?: readonly string[] } = {}) => own(unnamed(await bundled(entry, [readied(core)], { format: "cjs", metafile })), more);
const from = (name: string, file: string) => `export { default as ${name} } from ${quoted(join(home, file))};\n`;

const core = {
  shared: await factory(from("clock", "clock.ts") + from("telling", "telling.ts")),
  engine: await factory(["factories", "nodes", "lists"].map(name => from(name, name + ".ts")).join("") + from("ui", "ui.ts") + `export * as core from "@gemma/core";`, { core: true }),
};
const graphics = ["pass", "resize", "develop"], source = (name: string) => join(libraries, "graphics", name + ".ts");
const nodes = await factory(graphics.map(name => `import * as ${name} from ${quoted(source(name))};\n`).join("") +
  files.map((file, i) => `import kind${i} from ${quoted(file)};\n`).join("") +
  `export const graphics = { ${graphics.map(name => `"${name}.ts": ${name}`)} }, kinds = [${files.map((_, i) => "kind" + i)}];`, { more: words, metafile: true });
const used = scenes.flatMap(({ kinds, needed, live: [, entries], recorded }) => entries.filter(({ id }) => needed.includes(id) && !recorded[id]).map(({ kind }) => files[kinds[kind]]));
const active = new Set([...used, ...graphics.map(source)]), helpers = new Map<string, string>();
for (const path of active) {
  for (const next of linked(path)) active.add(next);
  for (const file of workers.get(path) ?? []) helpers.set(new URL(file, "file://" + placed(path)).pathname, resolve(dirname(path), file));
}
const threads: string[] = [];
for (const [place, file] of helpers) {
  const text = await factory(`import ${quoted(file)};`);
  threads.push(`${quoted(place)}: ["${hashed(text)}", ${text}]`);
}

const seen = new Map<bigint, readonly [names: readonly string[], text: string]>(), made = () => `export const ${Object.entries(core).map(([name, text]) => `${name} = ${text}`).join(",\n")};
export const words = ${quoted(words)};`;
const needed = () => `export const nodes = ${nodes};
export const helpers = { ${threads.join(",\n")} };
export const woven = { ${[...seen].map(([key, [names, text]]) => `"${key}": function (${names}) { ${text} }`).join(",\n")} };`;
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
const trial = join(here, ".rehearsal.mjs");
writeFileSync(trial, await bundled(`import { rehearsal } from ${quoted(join(here, "rehearsal.ts"))};
${needed()}
export const rehearse = rehearsal({ nodes, helpers });`, [local, packed], { format: "esm" }));
const { rehearse }: { readonly rehearse: ReturnType<typeof rehearsal> } = await import(trial);
rmSync(trial);

const written = new Map<string, string | Uint8Array>(), faults: Record<string, readonly (readonly [node: string, said: string])[]> = {}, lacks: typeof faults = {}, plains: Record<string, Told> = {}, broken: Record<string, string> = {}, plans: (readonly [name: string, plan: Plan])[] = [], tooMany = "This graphics card takes only";
const under = (path: string, folder: string) => path.startsWith(folder.endsWith(sep) ? folder : folder + sep);
const kept = (name: string, bytes: string | Uint8Array) => {
  const end = extname(name), file = `${basename(name, end)}-${hashed(bytes)}${end}`;
  written.set(file, bytes);
  return file;
};
const bundle = (entry: string, plugins: Bun.BunPlugin[]) => bundled(entry, plugins, { format: "esm" });
function woven<F extends Function>(names: readonly string[], text: string) {
  seen.set(hash(text), [names, text]);
  return new Function(...names, text) as F;
}
function drawn({ size: [width, height], colors, cover }: Still) {
  const layer = (file: string, more = "") => `<image width="${width}" height="${height}"${more} href="data:image/jpeg;base64,${readFileSync(file, "base64")}"/>`;
  const inside = cover ? `<mask id="a" maskUnits="userSpaceOnUse">${layer(cover)}</mask>${layer(colors, ' mask="url(#a)"')}` : layer(colors);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${inside}</svg>`;
}
const strings = (value: unknown, swap: (text: string, key: string) => unknown, key = ""): unknown => typeof value === "string" ? swap(value, key) : Array.isArray(value) ? value.map(item => strings(item, swap, key))
  : value && typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([key, item]) => [key, strings(item, swap, key)])) : value;
const isShader = (text: string) => /\bfn\s+\w+\s*\(/.test(text), remarks = (code: string) => code.match(/\/\/.*[^\s/].*|\/\*[^]*?\*\//g) ?? [];
const programs = (config: object, ports: object) => Object.fromEntries(Object.entries(config).map(([key, value]) => [key, key in ports ? value : strings(value, text => !isShader(text) ? text
  : bare(text).replace(/(?<=^|[;}])([ \t]*)name[ \t]+[^\s!-/:-@[-`{-~][^;\n]*;/gm, "$1").replace(/(?<=^|[;}])([ \t]*(?:input|output)[ \t]+[^\s!%&(*-/:->[^|~][^;"\n]*?)[ \t]*,[ \t]*"[^"\n]*"([ \t]*;)/gm, "$1$2"))]));
const leanest = ({ interface: { labels: { inputs: labels }, words: _, refused: __, config, ...spec }, ...step }: Step): Step => ({ ...step, interface: { ...spec, config: programs(config, spec.inputs), labels: { inputs: labels } } });
const nameless = ({ interface: { files: _, labels, ...spec }, ...step }: Step): Step => ({ ...step, interface: { ...spec, labels: { inputs: Object.fromEntries(Object.keys(labels.inputs).map(port => [port, port])) } } });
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
function at(value: unknown, pointer: string) {
  for (const part of pointer.split("/").slice(1)) {
    const field = part.replaceAll("~1", "/").replaceAll("~0", "~");
    if (!value || typeof value !== "object" || !Object.hasOwn(value, field)) return;
    value = (value as Table<unknown>)[field];
  }
  return value;
}

function literal(kind: number, path: string) {
  const sources = new Set([files[kind]]);
  for (const file of sources) {
    const code = scripts.get(file);
    if (code && (code.includes(quoted(path)) || code.includes("'" + path + "'") || code.includes("`" + path + "`"))) return true;
    for (const imported of linked(file)) sources.add(imported);
  }
  return false;
}

const list = new Intl.ListFormat("en");
for (const { name, root, needed, recorded, still, ...given } of scenes) {
  const assets: Record<string, string> = {}, folders: Record<string, readonly Entry[]> = {}, takes = Object.fromEntries(Object.entries(recorded).map(([id, file]) => [id, new Uint8Array(readFileSync(file))]));
  const look = (path: string, whole?: boolean): ReturnType<Asset> => {
    const bytes = asset(path, root, whole);
    if (bytes && !Buffer.isBuffer(bytes)) {
      if (whole) folders[path] = bytes;
      return bytes;
    }
    if (bytes) assets[path] ??= kept(path.startsWith("/made/") ? "part.wasm" : basename(path), extname(path) === ".wgsl" ? bare(bytes.toString()) : bytes);
    return bytes && bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  };
  const [ids, all, hz] = [given.live[0].filter(id => needed.includes(id)), given.live[1].filter(({ id }) => needed.includes(id)), given.live[2]], steps = all.map(step => strings(leanest(step), text => masked(text, root)) as Step), scene: Scene = { ...given, live: [ids, steps, hz] };
  const liveFiles: ((world: World) => void)[] = [], models = new Set<string>(), missing: [string, string][] = [], chosenFiles = new Map<string, Set<string>>();
  const address = (text: string) => text.trim().replace(/^file:\/\//, "").replace(/^\/at\/\d+\/(?=folder-\d)/, "/").replace(/^\/at\/\d+\//, "").replace(/%3f/gi, "?");
  function include(id: string, slot: FileSlot, value: unknown) {
    const chosen = at(value, slot.at);
    if (typeof chosen !== "string" || !chosen.trim() || chosen.includes("://") && !chosen.startsWith("file://")) return;
    const path = address(chosen);
    if (slot.endings.length && !slot.endings.includes(extname(path).slice(1).toLowerCase())) return;
    const place = realOf(path, root);
    if (!place || !statSync(place).isFile()) return;
    let choices = chosenFiles.get(id);
    if (!choices) chosenFiles.set(id, choices = new Set());
    choices.add(place);
    if (!Object.hasOwn(assets, path)) look(path);
    if (slot.role !== "model" || models.has(path)) return;
    models.add(path);
    try {
      for (const file of neighbors(place)) {
        const inner = relative(dirname(place), file);
        if (!look(join(dirname(path), inner).replaceAll("\\", "/"))) missing.push([id, `The model needs ${inner}.`]);
        else choices.add(file);
      }
    } catch {
      missing.push([id, `Cannot read the files of ${basename(path)}.`]);
    }
  }
  for (const { id, sources, interface: { files, config, unused } } of steps) for (const slot of files ?? []) {
    if (slot.role === "target" || slot.role === "folder" || unused?.includes(slot.key)) continue;
    const from = sources[slot.key];
    if (!slot.fed) include(id, slot, config[slot.key]);
    else if (from) {
      let last: unknown;
      liveFiles.push(world => {
        const value = world.gave(from.node, from.port);
        if (value !== last) include(id, slot, last = value);
      });
    }
  }
  const { faults: found, shaders, plain, broke, lacks: missed, codes, reads } = await rehearse(look, woven, decode, scene, takes, world => liveFiles.forEach(take => take(world)));
  const told = (from: Table<string>, wanted: (said: string) => boolean = () => true) => Object.entries(from).filter(([, said]) => wanted(said)).map(([node, said]) => [node, shownIn(said.split("\n    at ")[0])] as const);
  const real = (path: string) => realOf(path.replace(/^\/at\/\d+(?=\/)/, ""), root), used = new Set<string>(), spare = new Set<string>();
  const computed = steps.flatMap(({ id, kind, interface: { config } }) => {
    const paths = reads.get(id);
    if (!paths) return [];
    const choices = chosenFiles.get(id), settings = Object.values(config);
    const names = [...paths].filter(path => {
      const file = address(path);
      return Object.hasOwn(assets, file) && !choices?.has(real(file) ?? "") && !settings.includes(path) && !literal(scene.kinds[kind], shownIn(path));
    });
    if (!names.length) return [];
    const seen = list.format(names.map(path => `“${shownIn(path)}”`));
    return [[id, `The trial run read ${seen}, so choose any other files in this node’s file settings to include them in the export.`] as const];
  });
  const use = (path = "") => { for (let at = path; at && !used.has(at); at = dirname(at)) used.add(at); };
  for (const path of Object.keys(assets)) use(real(path));
  for (const [path, entries] of Object.entries(folders)) {
    const own = real(path) ?? "", kept = entries.filter(([name]) => used.has(join(own, name)));
    folders[path] = kept;
    if (kept.length < entries.length) spare.add(own);
  }
  for (const path of Object.keys(folders)) if (!folders[path].length && !used.has(real(path) ?? "") && Object.keys(folders).some(other => other !== path && under(real(path) ?? "", real(other) ?? ""))) delete folders[path];
  const whole = tight([...codes].map(bare).join("\n")), open = told(missed, said => said.includes(tooMany)).length ? [] : steps.filter(({ kind }) => isOpen(scene.kinds[kind], whole)).map(({ id }) => [id, "Browsers without WebGPU know only the shaders that this node used in a trial run"] as const);
  const notes = steps.filter(({ kind, interface: spec }) => spare.size && foreign.has(dirname(files[scene.kinds[kind]])) && spec.files?.some(slot => slot.role === "folder")).map(({ id }) => [id, "The page holds only the files that this node used in a trial run, and no other names from the folder"] as const);
  const heard = new Set([...codes].flatMap(remarks)), live = strings(steps.map(nameless), text => isShader(text) && remarks(text).some(remark => heard.has(remark)) ? bare(text) : text) as readonly Step[];
  faults[name] = [...told(found), ...missing, ...computed, ...notes, ...open];
  lacks[name] = told(missed, said => said.includes(tooMany));
  plains[name] = plain;
  if (broke) broken[name] = shownIn(broke);
  for (const path of blobs.keys()) look(path);
  const recordings = Object.fromEntries(Object.entries(takes).map(([id, bytes]) => [id, kept("recorded.bin", deflateRawSync(bytes, { level: 9 }))]));
  if (still) written.set(name + ".svg", drawn(still));
  plans.push([name, { ...scene, live: [ids, live, hz], folders, assets, recorded: recordings, shaders }]);
}
const engine = kept("engine.js", await bundle(`import ${quoted(join(here, "worker.ts"))};`, [packed])), kinds = kept("nodes.js", await bundle(needed(), [packed]));
const gl = { engine: kept("webgl.js", await bundle(`export * from ${quoted(join(here, "webgl.ts"))};`, [])), words: "$words" };
for (const [name, plan] of plans) written.set(name + ".json", quoted({ engine, nodes: kinds, gl, ...plan }));
const guide = (await bundle(`import ${quoted(join(here, "gemma.ts"))};`, [])).replace("$engine", engine);
written.set("gemma.js", `"Gemma ${hashed(guide)}";\n${guide}`);

mkdirSync(out, { recursive: true });
for (const [file, bytes] of written) writeFileSync(join(out, file), bytes);
const sizes = [...written].map(([file, bytes]) => [file, Buffer.byteLength(bytes)]);
process.stdout.write(quoted({ sizes, faults, lacks, plains, broken }) + "\n", () => process.exit());
