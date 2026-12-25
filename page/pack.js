import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, join, relative } from "node:path";
import { partsOf } from "./parts.js";
import { deflateRawSync } from "node:zlib";
import { hash } from "./shims.js";

const { sources: home, libraries, out, prelude, files, scenes } = JSON.parse(await Bun.stdin.text());
const here = import.meta.dirname, words = prelude.slice(prelude.indexOf("{") + 1, prelude.indexOf("}")).match(/\w+/g);
const given = ["globalThis", "self", "SharedArrayBuffer", "Bun", "process", "Buffer", "Atomics", "require"];
const names = partsOf(readFileSync(join(home, "bun.js"), "utf8")), helpers = new Map(), blobs = new Map(), links = new Map();
const first = join(here, "first.js");
const hashed = bytes => createHash("sha256").update(bytes).digest("hex").slice(0, 10);
const quoted = JSON.stringify;

const foreign = new Set(files.filter(file => relative(libraries, file).startsWith("..")).map(file => dirname(file)));
const folders = [["/gemma/", libraries], ...[...foreign].map((folder, i) => [`/project/${i}/`, folder])];
const placed = file => folders.flatMap(([name, folder]) => {
  const inner = relative(folder, file);
  return inner.startsWith("..") ? [] : [name + inner.replaceAll("\\", "/")];
})[0] ?? "/other/" + hashed(file) + "/" + basename(file);
const found = url => {
  const [name, folder] = folders.find(([name]) => url.startsWith(name)) ?? [];
  return name && join(folder, url.slice(name.length));
};

const readied = core => ({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^(node:|bun$|bun:)/ }, ({ path }) => ({ path, external: true }));
    build.onResolve({ filter: /^webgpu$/ }, () => ({ path: "webgpu", namespace: "made" }));
    build.onResolve({ filter: /^@gemma\/core$/ }, ({ path }) => core ? { path: join(libraries, "core", "index.js") } : { path, external: true });
    build.onLoad({ filter: /./, namespace: "made" }, () => ({ loader: "js", contents: `import { webgpu } from ${quoted(join(here, "gpu.js"))};\nexport const { globals, create } = webgpu();` }));
    build.onLoad({ filter: /\.m?js$/ }, ({ path }) => {
      if (path === first) return;
      let text = readFileSync(path, "utf8");
      const place = placed(path);
      text = text.replaceAll("import.meta.url", quoted("file://" + place)).replace(/\w+\.toByteArray\("(AGFz[\w+/=]+)"\)/g, (_, code) => {
        const bytes = Buffer.from(code, "base64"), url = `/made/${hashed(bytes)}.wasm`;
        blobs.set(url, bytes);
        return `require("node:fs").readFileSync(${quoted(url)})`;
      });
      return { contents: text, loader: "js" };
    });
  },
});

const reader = new Bun.Transpiler({ loader: "js" });
function linked(path) {
  if (!links.has(path)) {
    const text = readFileSync(path, "utf8"), near = reader.scanImports(text).map(({ path }) => path).filter(name => !/^(node:|bun\b|webgpu$|@gemma\/core$)/.test(name));
    links.set(path, {
      files: near.flatMap(name => { try { return [Bun.resolveSync(name, dirname(path))]; } catch { return []; } }).filter(file => /\.m?js$/.test(file)),
      helpers: text.includes('Symbol.for("gemma.connect")') ? [...text.matchAll(/new URL\("(\.[^"]+\.js)", import\.meta\.url\)/g)].map(([, file]) => join(dirname(path), file)) : [],
    });
  }
  return links.get(path);
}
function helpersFor(files) {
  const all = new Set(files);
  for (const file of all) for (const next of linked(file).files) all.add(next);
  return [...all].flatMap(file => linked(file).helpers);
}
const used = scenes.flatMap(({ kinds, live: [, entries], recorded }) => entries.filter(({ id }) => !recorded[id]).map(({ kind }) => files[kinds[kind]]));
for (const file of helpersFor([...used, ...["pass", "resize", "develop"].map(name => join(libraries, "graphics", name + ".js"))])) helpers.set(placed(file), file);

async function bundled(entry, plugins, options) {
  const { outputs } = await Bun.build({ entrypoints: [first], files: { [first]: entry }, plugins, target: "browser", minify: true, ...options });
  return outputs[0].text();
}

const own = (text, more = []) => `function (${[...given, ...more].join(", ")}) { const module = { exports: {} }, exports = module.exports;\n${text}\nreturn module.exports; }`;
const factory = async (entry, { core, more } = {}) => own(await bundled(entry, [readied(core)], { format: "cjs" }), more);
const from = (name, file) => `export { default as ${name} } from ${quoted(join(home, file))};\n`;

const parts = {
  shared: await factory(from("clock", "clock.js") + from("telling", "telling.js")),
  engine: await factory([...names, "nodes", "lists", "pictures", "ui"].map(name => from(name, name + ".js")).join("") + `export * as core from "@gemma/core";`, { core: true }),
  nodes: await factory(["pass", "resize", "develop"].map(name => `import * as ${name} from ${quoted(join(libraries, "graphics", name + ".js"))};\n`).join("") +
    files.map((file, i) => `import kind${i} from ${quoted(file)};\n`).join("") +
    `export const graphics = { ${["pass", "resize", "develop"].map(name => `"${name}.js": ${name}`)} }, kinds = [${files.map((_, i) => "kind" + i)}];`, { more: words }),
};
const threads = new Map();
for (const [place, file] of helpers) threads.set(place, await factory(`import ${quoted(file)};`));

const seen = new Map(), made = () => `export const ${Object.entries(parts).map(([name, text]) => `${name} = ${text}`).join(",\n")};
export const helpers = { ${[...threads].map(([place, text]) => `${quoted(place)}: ${text}`).join(",\n")} };
export const woven = { ${[...seen].map(([key, [names, text]]) => `"${key}": function (${names}) { ${text} }`).join(",\n")} };
export const names = ${quoted(names)}, words = ${quoted(words)};`;
const packed = { name: "parts", setup(build) {
  build.onResolve({ filter: /^gemma:parts$/ }, () => ({ path: "parts", namespace: "made" }));
  build.onLoad({ filter: /./, namespace: "made" }, () => ({ contents: made(), loader: "js" }));
} };

function asset(path, root) {
  if (blobs.has(path)) return blobs.get(path);
  const file = [found(path), join(root, path), path].find(file => file && statSync(file, { throwIfNoEntry: false })?.isFile());
  return file ? readFileSync(file) : null;
}
const rehearsal = `import { worlds } from ${quoted(join(here, "world.js"))};
export const rehearse = async (asset, weave, scene, recorded) => {
  const world = worlds(asset, weave)(scene, { asset, recorded });
  for (let tick = 0; tick < 3; tick++) await world.advance((tick + 0.5) / world.hz);
  const { faults } = world;
  world.close();
  return faults;
};`;

const trial = join(here, ".rehearsal.mjs");
writeFileSync(trial, await bundled(rehearsal, [packed], { format: "esm" }));
const { rehearse } = await import(trial);
rmSync(trial);

const written = new Map(), faults = {}, bare = "This browser has no WebGPU";
const kept = (name, bytes) => {
  const end = extname(name), file = `${basename(name, end)}-${hashed(bytes)}${end}`;
  written.set(file, bytes);
  return file;
};
const weave = (names, text) => {
  seen.set(hash(text), [names, text]);
  return new Function(...names, text);
};
for (const { name, root, recorded, ...scene } of scenes) {
  const assets = {}, takes = Object.fromEntries(Object.entries(recorded).map(([id, file]) => [id, new Uint8Array(readFileSync(file))])), look = path => {
    const bytes = asset(path, root);
    if (bytes) assets[path] ??= kept(path.startsWith("/made/") ? "part.wasm" : basename(path), bytes);
    return bytes && bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
  };
  faults[name] = Object.entries(await rehearse(look, weave, structuredClone(scene), takes)).filter(([, said]) => !said.includes(bare)).map(([node, said]) => [node, said.split("\n    at ")[0]]);
  for (const path of blobs.keys()) look(path);
  const recordings = Object.fromEntries(Object.entries(takes).map(([id, bytes]) => [id, kept("recorded.bin", deflateRawSync(bytes, { level: 9 }))]));
  written.set(name + ".json", quoted({ ...scene, assets, recorded: recordings }));
}
const engine = kept("engine.js", await bundled(`import ${quoted(join(here, "worker.js"))};`, [packed], { format: "esm" }));
written.set("gemma.js", (await bundled(`import ${quoted(join(here, "gemma.js"))};`, [], { format: "esm" })).replace("$engine", engine));

mkdirSync(out, { recursive: true });
const old = readdirSync(out), text = file => readFileSync(join(out, file), "utf8");
for (const file of old.filter(file => file.endsWith(".json"))) try {
  const { assets, live, recorded = {} } = JSON.parse(text(file));
  if (assets && live) for (const gone of [file, ...Object.values(assets), ...Object.values(recorded)]) rmSync(join(out, basename(gone)), { force: true });
} catch {}
if (old.includes("gemma.js")) for (const [gone] of text("gemma.js").matchAll(/engine-[0-9a-f]{10}\.js/g)) rmSync(join(out, gone), { force: true });
for (const [file, bytes] of written) writeFileSync(join(out, file), bytes);
const sizes = [...written].map(([file, bytes]) => [file, Buffer.byteLength(bytes)]);
process.stdout.write(quoted({ sizes, faults }) + "\n", () => process.exit());
