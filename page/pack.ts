import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, extname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { deflateRawSync } from "node:zlib";
import type { Table } from "../libraries/core/index.ts";
import type { Entry as Step } from "../src/types.ts";
import { bare, type Told } from "./gpu.ts";
import { hushed, type Shader } from "./hushed.ts";
import { partsOf } from "./parts.ts";
import type { Port, rehearsal } from "./rehearsal.ts";
import { hash, type Asset, type Entry } from "./shims.ts";
import type { Decode, Scene } from "./world.ts";

interface Still { readonly size: readonly [width: number, height: number]; readonly colors: string; readonly cover?: string | null }
interface Task extends Scene { readonly name: string; readonly root: string; readonly needed: readonly string[]; readonly recorded: Table<string>; readonly still?: Still | null }
interface Order { readonly sources: string; readonly libraries: string; readonly linked?: string | null; readonly out: string; readonly prelude: string; readonly files: readonly string[]; readonly scenes: readonly Task[] }
interface Plan extends Scene { readonly folders: Table<readonly Entry[]>; readonly assets: Table<string>; readonly recorded: Table<string>; readonly shaders: Told }
type Options = Partial<Omit<Bun.BuildConfig, "entrypoints">>;

const { sources: home, libraries, linked: link, out, prelude, files, scenes }: Order = JSON.parse(await Bun.stdin.text());
const here = import.meta.dirname, words = prelude.slice(prelude.indexOf("{") + 1, prelude.indexOf("}")).match(/\w+/g) ?? [];
const given = ["globalThis", "self", "SharedArrayBuffer", "Bun", "process", "Buffer", "Atomics", "require"];
const names = partsOf(readFileSync(join(home, "bun.ts"), "utf8")), helpers = new Map<string, string>(), blobs = new Map<string, Buffer>(), rooms = new Map<string, string>(), links = new Map<string, { readonly files: readonly string[]; readonly helpers: readonly string[] }>();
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
      rooms.set(dirname(path), dirname(place));
      if (foreign.has(dirname(path))) text = hushed(text);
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
const used = scenes.flatMap(({ kinds, needed, live: [, entries], recorded }) => entries.filter(({ id }) => needed.includes(id) && !recorded[id]).map(({ kind }) => files[kinds[kind]]));
for (const file of helpersFor([...used, ...["pass", "resize", "develop"].map(name => join(libraries, "graphics", name + ".ts"))])) helpers.set(placed(file), file);

async function bundled(entry: string, plugins: Bun.BunPlugin[], options: Options) {
  const { outputs } = await Bun.build({ entrypoints: [first], files: { [first]: entry }, plugins, target: "browser", minify: true, ...options });
  return outputs[0].text();
}

const own = (text: string, more: readonly string[] = []) => `function (${[...given, ...more].join(", ")}) { const module = { exports: {} }, exports = module.exports;\n(() => {\n${text}\n})();\nreturn module.exports; }`;
const unnamed = (text: string) => housed([...rooms].filter(([room]) => dirname(room) !== room).sort(([a], [b]) => b.length - a.length)
  .reduce((text, [room, place]) => text.replaceAll(quoted(room), quoted(place)).replaceAll(quoted(room + sep).slice(0, -1), quoted(place + "/").slice(0, -1)), text)
  .replace(/"(\/[^"\\\n]+)(?=")/g, (whole, path: string) => isPlace(path) ? quoted(placeOf(path)).slice(0, -1) : whole), hides(homedir()));
const factory = async (entry: string, { core, more }: { readonly core?: boolean; readonly more?: readonly string[] } = {}) => own(unnamed(await bundled(entry, [readied(core)], { format: "cjs" })), more);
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
const local: Bun.BunPlugin = { name: "local", setup(build) { build.onResolve({ filter: /^node:/ }, ({ path }) => ({ path, external: true })); } };
const packed: Bun.BunPlugin = { name: "parts", setup(build) {
  build.onResolve({ filter: /^gemma:parts$/ }, () => ({ path: "parts", namespace: "made" }));
  build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, namespace: "far" }));
  build.onLoad({ filter: /./, namespace: "far" }, () => ({ contents: `throw new Error("A web page can't use the programs of a computer.");`, loader: "js" }));
  build.onLoad({ filter: /./, namespace: "made" }, () => ({ contents: made(), loader: "js" }));
} };

function realOf(path: string, root: string) {
  const whole = shownIn(path);
  return [found(path), whole === path ? join(root, path) : whole, ...partsIn(path).length > 1 ? [] : [path]].find(file => file && existsSync(file));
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
const nameless = (step: Step): Step => ({ ...step, interface: { ...step.interface, labels: { inputs: Object.fromEntries(Object.keys(step.interface.labels.inputs).map(port => [port, port])) } } });
const textOf = (kind: number) => [files[kind], ...linked(files[kind]).files].filter((file, i) => !i || foreign.has(dirname(file))).map(file => readFileSync(file, "utf8")).join("\n");
const tight = (text: string) => text.replace(/\\n|\s/g, "");
function isOpen(kind: number, seen: string) {
  const file = files[kind];
  return foreign.has(dirname(file)) && [file, ...linked(file).files].some(file => {
    const code = readFileSync(file, "utf8"), shaders: Shader[] = [], fixed = new Set([...code.matchAll(/^(?:export )?(?:const|import) .*$/gm)].flatMap(([line]) => [...line.matchAll(/\b(\w+)(?= =|[ ,}])/g)].map(([name]) => name)));
    hushed(code, shader => shaders.push(shader));
    return foreign.has(dirname(file)) && shaders.some(({ texts, inner }) => inner.some(text => /[^\w.$\s+*/-]/.test(text) || [...text.matchAll(/(?<![\w.])[a-zA-Z_$]\w*/g)].some(([name]) => !fixed.has(name)))
      || texts.some(text => text.split(/\n|\\n/).some(line => !/^\s*(?:name|input|output)\b/.test(line) && !seen.includes(tight(line)))));
  });
}
const reads = (kind: number) => /\bwatchFile\b|\breadFile/.test(textOf(kind)) && !/\breaddir/.test(textOf(kind));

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
  const after = ([node, port]: Port) => steps.filter(({ sources }) => Object.values(sources).some(from => from.node === node && from.port === port));
  const texts = steps.flatMap(({ id, interface: { outputs } }) => Object.keys(outputs).filter(port => /"(?:string|address)"/.test(quoted(outputs[port]))).map((port): Port => [id, port])).filter(port => after(port).length);
  const readers = new Set(texts.filter(port => {
    const behind = new Set(after(port));
    for (const { id, interface: { outputs } } of behind) for (const port of Object.keys(outputs)) for (const step of after([id, port])) behind.add(step);
    return [...behind].some(({ kind }) => reads(scene.kinds[kind]));
  }));
  const { faults: found, shaders, plain, broke, lacks: missed, codes, said } = await rehearse(look, woven, decode, scene, takes, texts);
  const told = (from: Table<string>, wanted: (said: string) => boolean = () => true) => Object.entries(from).filter(([, said]) => wanted(said)).map(([node, said]) => [node, shownIn(said.split("\n    at ")[0])] as const);
  const real = (path: string) => realOf(path.replace(/^\/at\/\d+(?=\/)/, ""), root), used = new Set<string>(), spare = new Set<string>();
  const use = (path = "") => { for (let at = path; at && !used.has(at); at = dirname(at)) used.add(at); };
  texts.forEach((port, i) => {
    for (const text of said[i]) {
      const path = text.replace(/^\/at\/\d+\/(?=folder-\d)/, "/").replace(/^\/at\/\d+\//, ""), file = path && !path.includes("\n") && real(path);
      if (!file) continue;
      use(file);
      if (readers.has(port) && statSync(file).isFile()) look(path);
    }
  });
  for (const path of Object.keys(assets)) use(real(path));
  for (const [path, entries] of Object.entries(folders)) {
    const own = real(path) ?? "", kept = entries.filter(([name]) => used.has(join(own, name)));
    folders[path] = kept;
    if (kept.length < entries.length) spare.add(own);
  }
  for (const path of Object.keys(folders)) if (!folders[path].length && !used.has(real(path) ?? "") && Object.keys(folders).some(other => other !== path && under(real(path) ?? "", real(other) ?? ""))) delete folders[path];
  const whole = tight([...codes].map(bare).join("\n")), open = told(missed, said => said.includes(tooMany)).length ? [] : steps.filter(({ kind }) => isOpen(scene.kinds[kind], whole)).map(({ id }) => [id, "Browsers without WebGPU know only the shaders that this node used in a trial run"] as const);
  const notes = steps.filter(({ kind }) => foreign.has(dirname(files[scene.kinds[kind]])) && /\breaddir/.test(textOf(scene.kinds[kind])) && spare.size).map(({ id }) => [id, "The page holds only the files that this node used in a trial run, and no other names from the folder"] as const);
  const heard = new Set([...codes].flatMap(remarks)), live = strings(steps.map(nameless), text => isShader(text) && remarks(text).some(remark => heard.has(remark)) ? bare(text) : text) as readonly Step[];
  faults[name] = [...told(found), ...notes, ...open];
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
