import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, extname, isAbsolute, join, relative, sep } from "node:path";
import { deflateRawSync } from "node:zlib";
import type { Table } from "../libraries/core/index.ts";
import type { Told } from "./gpu.ts";
import { partsOf } from "./parts.ts";
import { hash, type Asset, type Entry } from "./shims.ts";
import type { Decode, Scene } from "./world.ts";

interface Still { readonly size: readonly [width: number, height: number]; readonly colors: string; readonly cover?: string | null }
interface Task extends Scene { readonly name: string; readonly root: string; readonly recorded: Table<string>; readonly still?: Still | null }
interface Order { readonly sources: string; readonly libraries: string; readonly linked?: string | null; readonly out: string; readonly prelude: string; readonly files: readonly string[]; readonly scenes: readonly Task[] }
interface Plan extends Scene { readonly folders: Table<readonly Entry[]>; readonly assets: Table<string>; readonly recorded: Table<string>; readonly shaders: Told }
type Rehearse = (asset: Asset, weave: typeof woven, decode: Decode, scene: Scene, recorded: Table<Uint8Array>) => Promise<{ readonly faults: Table<string>; readonly shaders: Told }>;
type Options = Partial<Omit<Bun.BuildConfig, "entrypoints">>;

const { sources: home, libraries, linked: link, out, prelude, files, scenes }: Order = JSON.parse(await Bun.stdin.text());
const here = import.meta.dirname, words = prelude.slice(prelude.indexOf("{") + 1, prelude.indexOf("}")).match(/\w+/g) ?? [];
const given = ["globalThis", "self", "SharedArrayBuffer", "Bun", "process", "Buffer", "Atomics", "require"];
const names = partsOf(readFileSync(join(home, "bun.ts"), "utf8")), helpers = new Map<string, string>(), blobs = new Map<string, Buffer>(), links = new Map<string, { readonly files: readonly string[]; readonly helpers: readonly string[] }>();
const first = join(here, "first.js");
const hashed = (bytes: string | Uint8Array) => createHash("sha256").update(bytes).digest("hex").slice(0, 10);
const quoted = JSON.stringify;
const script = /\.[cm]?([jt]sx?)$/, loaders = ["js", "jsx", "ts", "tsx"] as const, loaderOf = (path: string) => loaders.find(loader => loader === script.exec(path)?.[1]) ?? "js", readers = new Map(loaders.map(loader => [loader, new Bun.Transpiler({ loader })]));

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

function near(name: string, from: string) {
  const path = Bun.resolveSync(name, from);
  if (link && link !== libraries && name.startsWith("@gemma/") && path.startsWith(link + sep)) throw new Error(`Cannot find module "${name}"`);
  return path;
}

const readied = (core?: boolean): Bun.BunPlugin => ({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, external: true }));
    build.onResolve({ filter: /^webgpu$/ }, () => ({ path: "webgpu", namespace: "made" }));
    build.onResolve({ filter: /^@gemma\/core$/ }, ({ path }) => core ? { path: join(libraries, "core", "index.ts") } : { path, external: true });
    build.onResolve({ filter: /^@gemma\/(?!core$)/ }, ({ path, importer }) => {
      const [, name, file] = path.split("/"), own = join(libraries, name);
      for (const from of [dirname(importer), own]) try { return { path: near(path, from) }; } catch {}
      return { path: join(own, file) };
    });
    build.onLoad({ filter: /./, namespace: "made" }, () => ({ loader: "js", contents: `export { globals, create } from "node:webgpu";` }));
    build.onLoad({ filter: script }, ({ path }) => {
      if (path === first) return;
      let text = readFileSync(path, "utf8");
      const place = placed(path);
      text = text.replaceAll("import.meta.url", quoted("file://" + place)).replace(/\w+\.toByteArray\("(AGFz[\w+/=]+)"\)/g, (_, code: string) => {
        const bytes = Buffer.from(code, "base64"), url = `/made/${hashed(bytes)}.wasm`;
        blobs.set(url, bytes);
        return `require("node:fs").readFileSync(${quoted(url)})`;
      });
      return { contents: text, loader: loaderOf(path) };
    });
  },
});

function linked(path: string) {
  let known = links.get(path);
  if (!known) {
    const text = readFileSync(path, "utf8"), wanted = (readers.get(loaderOf(path))?.scanImports(text) ?? []).map(({ path }) => path).filter(name => !/^(node:|bun\b|webgpu$|@gemma\/core$)/.test(name));
    links.set(path, known = {
      files: wanted.flatMap(name => { try { return [near(name, dirname(path))]; } catch { return []; } }).filter(file => script.test(file)),
      helpers: text.includes('Symbol.for("gemma.connect")') ? [...text.matchAll(/new URL\("(\.[^"]+\.[cm]?[jt]s)", import\.meta\.url\)/g)].map(([, file]) => join(dirname(path), file)) : [],
    });
  }
  return known;
}
function helpersFor(files: readonly string[]) {
  const all = new Set(files);
  for (const file of all) for (const next of linked(file).files) all.add(next);
  return [...all].flatMap(file => linked(file).helpers);
}
const used = scenes.flatMap(({ kinds, live: [, entries], recorded }) => entries.filter(({ id }) => !recorded[id]).map(({ kind }) => files[kinds[kind]]));
for (const file of helpersFor([...used, ...["pass", "resize", "develop"].map(name => join(libraries, "graphics", name + ".ts"))])) helpers.set(placed(file), file);

async function bundled(entry: string, plugins: Bun.BunPlugin[], options: Options) {
  const { outputs } = await Bun.build({ entrypoints: [first], files: { [first]: entry }, plugins, target: "browser", minify: true, ...options });
  return outputs[0].text();
}

const own = (text: string, more: readonly string[] = []) => `function (${[...given, ...more].join(", ")}) { const module = { exports: {} }, exports = module.exports;\n(() => {\n${text}\n})();\nreturn module.exports; }`;
const factory = async (entry: string, { core, more }: { readonly core?: boolean; readonly more?: readonly string[] } = {}) => own(await bundled(entry, [readied(core)], { format: "cjs" }), more);
const from = (name: string, file: string) => `export { default as ${name} } from ${quoted(join(home, file))};\n`;

const core = {
  shared: await factory(from("clock", "clock.ts") + from("telling", "telling.ts")),
  engine: await factory([...names, "nodes", "lists", "pictures"].map(name => from(name, name + ".ts")).join("") + from("ui", "ui.ts") + `export * as core from "@gemma/core";`, { core: true }),
};
const nodes = await factory(["pass", "resize", "develop"].map(name => `import * as ${name} from ${quoted(join(libraries, "graphics", name + ".ts"))};\n`).join("") +
  files.map((file, i) => `import kind${i} from ${quoted(file)};\n`).join("") +
  `export const graphics = { ${["pass", "resize", "develop"].map(name => `"${name}.ts": ${name}`)} }, kinds = [${files.map((_, i) => "kind" + i)}];`, { more: words });
const threads: string[] = [];
for (const [place, file] of helpers) {
  const text = await factory(`import ${quoted(file)};`);
  threads.push(`${quoted(place)}: ["${hashed(text)}", ${text}]`);
}

const seen = new Map<bigint, readonly [names: readonly string[], text: string]>(), made = () => `export const ${Object.entries(core).map(([name, text]) => `${name} = ${text}`).join(",\n")};
export const names = ${quoted(names)}, words = ${quoted(words)};`;
const needed = () => `export const nodes = ${nodes};
export const helpers = { ${threads.join(",\n")} };
export const woven = { ${[...seen].map(([key, [names, text]]) => `"${key}": function (${names}) { ${text} }`).join(",\n")} };`;
const packed: Bun.BunPlugin = { name: "parts", setup(build) {
  build.onResolve({ filter: /^gemma:parts$/ }, () => ({ path: "parts", namespace: "made" }));
  build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, namespace: "far" }));
  build.onLoad({ filter: /./, namespace: "far" }, () => ({ contents: `throw new Error("A web page can't use the programs of a computer.");`, loader: "js" }));
  build.onLoad({ filter: /./, namespace: "made" }, () => ({ contents: made(), loader: "js" }));
} };

function asset(path: string, root: string, whole?: boolean): Buffer | readonly Entry[] | null {
  const blob = blobs.get(path);
  if (blob) return blob;
  const file = [found(path), join(root, path), path].find(file => file && existsSync(file));
  if (!file) return null;
  if (!statSync(file).isDirectory()) return readFileSync(file);
  return whole ? readdirSync(file, { withFileTypes: true }).filter(({ name }) => !name.startsWith(".")).map((entry): Entry => [entry.name, statSync(join(file, entry.name), { throwIfNoEntry: false })?.isDirectory() ?? false]) : [];
}
async function decode(...[bytes, maxPixels]: Parameters<Decode>) {
  const { width, height } = await new Bun.Image(bytes, { maxPixels }).metadata();
  return { width, height, data: new Uint8Array(4 * width * height) };
}
const rehearsal = `import { feigned } from ${quoted(join(here, "feigned.ts"))};
import { webgpu } from ${quoted(join(here, "gpu.ts"))};
import { worlds } from ${quoted(join(here, "world.ts"))};
${needed()}
export const rehearse = async (asset, weave, decode, scene, recorded) => {
  async function play(webgpu, onto) {
    const world = worlds(path => path.startsWith("/made/") ? asset(path) : null, decode, webgpu)(structuredClone(scene), { asset, recorded, parts: { nodes, helpers, weave } });
    for (let tick = 0; tick < 12; tick++) {
      await world.advance((tick + 0.5) / world.hz, onto && 1);
      if (onto) world.hang(onto);
    }
    const { faults } = world;
    world.close();
    return faults;
  }
  const { webgpu: card, onto, told } = feigned();
  await play(card, onto).catch(() => {});
  return { faults: await play(webgpu), shaders: told };
};`;

const trial = join(here, ".rehearsal.mjs");
writeFileSync(trial, await bundled(rehearsal, [packed], { format: "esm" }));
const { rehearse }: { readonly rehearse: Rehearse } = await import(trial);
rmSync(trial);

const written = new Map<string, string | Uint8Array>(), faults: Record<string, readonly (readonly [node: string, said: string])[]> = {}, plans: (readonly [name: string, plan: Plan])[] = [], bare = "This browser has no WebGPU";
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
const strings = (value: unknown, swap: (text: string) => unknown): unknown => typeof value === "string" ? swap(value) : Array.isArray(value) ? value.map(item => strings(item, swap)) : value && typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([key, item]) => [key, strings(item, swap)])) : value;
const local = (path: string) => isAbsolute(path) && !/^\/(made|gemma|project|other)\/|^\/\/|\n/.test(path), under = (path: string, folder: string) => (path + sep).startsWith(folder.endsWith(sep) ? folder : folder + sep);
const ours = (path: string) => { const [root, first, ...rest] = path.split(sep); return first && rest.length > 1 && existsSync(root + sep + first); };
function masked({ folders, assets, live, ...plan }: Plan) {
  const said = new Set<string>(), tops = new Set(Object.keys(folders).filter(local)), away = Object.keys(assets).filter(local);
  strings(live, text => said.add(text));
  const holders = (path: string) => [...tops].filter(top => under(path, top)).sort((a, b) => b.length - a.length);
  for (const path of away) if (said.has(path)) tops.add(dirname(path));
  for (const path of away) if (!holders(path).length) tops.add(dirname(path));
  const moved = (path: string, top: string) => "/other/" + hashed(top) + path.slice(top.length).replaceAll("\\", "/");
  const placed = <T>(given: Table<T>) => Object.fromEntries(Object.entries(given).flatMap(([path, value]) => local(path) ? holders(path).map(top => [moved(path, top), value] as const) : [[path, value] as const]));
  const swap = (text: string) => {
    const [, way = "", path = ""] = /^((?:file:\/\/)?)([^]*)$/.exec(text) ?? [], top = local(path) && (holders(path)[0] ?? (ours(path) && (extname(path) ? dirname(path) : path)));
    return top ? way + moved(path, top) : text.replaceAll(homedir(), "~");
  };
  return { ...plan, folders: placed(folders), assets: placed(assets), live: strings(live, swap) };
}
for (const { name, root, recorded, still, ...scene } of scenes) {
  const assets: Record<string, string> = {}, folders: Record<string, readonly Entry[]> = {}, takes = Object.fromEntries(Object.entries(recorded).map(([id, file]) => [id, new Uint8Array(readFileSync(file))])), look = (path: string, whole?: boolean): ReturnType<Asset> => {
    const bytes = asset(path, root, whole);
    if (bytes && !Buffer.isBuffer(bytes)) {
      if (whole) folders[path] = bytes;
      for (const [name, folder] of bytes) if (!folder) look(join(path, name));
      return bytes;
    }
    if (bytes) assets[path] ??= kept(path.startsWith("/made/") ? "part.wasm" : basename(path), bytes);
    return bytes && bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  };
  const { faults: found, shaders } = await rehearse(look, woven, decode, scene, takes);
  faults[name] = Object.entries(found).filter(([, said]) => !said.includes(bare)).map(([node, said]) => [node, said.split("\n    at ")[0]]);
  for (const path of blobs.keys()) look(path);
  const recordings = Object.fromEntries(Object.entries(takes).map(([id, bytes]) => [id, kept("recorded.bin", deflateRawSync(bytes, { level: 9 }))]));
  if (still) written.set(name + ".svg", drawn(still));
  plans.push([name, { ...scene, folders, assets, recorded: recordings, shaders }]);
}
const engine = kept("engine.js", await bundle(`import ${quoted(join(here, "worker.ts"))};`, [packed])), kinds = kept("nodes.js", await bundle(needed(), [packed]));
for (const [name, plan] of plans) written.set(name + ".json", quoted({ engine, nodes: kinds, ...masked(plan) }));
written.set("gemma.js", (await bundle(`import ${quoted(join(here, "gemma.ts"))};`, [])).replace("$engine", engine));

mkdirSync(out, { recursive: true });
for (const [file, bytes] of written) writeFileSync(join(out, file), bytes);
const sizes = [...written].map(([file, bytes]) => [file, Buffer.byteLength(bytes)]);
process.stdout.write(quoted({ sizes, faults }) + "\n", () => process.exit());
