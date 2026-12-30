import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import type { NodeSignature } from "../src/signatures.ts";
import { pack, unpack, type Entry, type Listing } from "./table.ts";

const hash = (bytes: string | Uint8Array) => new Bun.CryptoHasher("sha256").update(bytes).digest("base64");
const keyOf = (root: string, file: string) => relative(root, file).split(sep).join("/");
const script = /\.[cm]?[jt]s$/i;
const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));

function sources(base: string) {
  const files: string[] = [];
  function walk(dir: string) {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (e.name === "node_modules") continue;
      const path = join(dir, e.name);
      if (e.isDirectory()) walk(path);
      else if (script.test(e.name) || ["package.json", "tsconfig.json", "setup.json"].includes(e.name)) files.push(keyOf(base, path));
    }
  }
  walk(join(base, "libraries"));
  if (existsSync(join(base, "src/shot/stage.json"))) {
    files.push("src/shot/stage.json");
    walk(join(base, "src/shot"));
  }
  return files.sort();
}

function fingerprint(base: string, files: string[], dependencies: string[]) {
  const parts = new Bun.CryptoHasher("sha256");
  function include(key: string, path: string) {
    parts.update(key).update("\0").update(hash(readFileSync(path)));
  }
  for (const name of ["package.json", "bun.lock", ...files, ...dependencies]) include(name, join(base, name));
  for (const name of readdirSync(import.meta.dir).sort()) {
    if (name.endsWith(".ts") && !name.endsWith(".test.ts")) include("reader/" + name, join(import.meta.dir, name));
  }
  include("signature", join(import.meta.dir, "../src/signatures.ts"));
  include("typescript", Bun.resolveSync("typescript/package.json", import.meta.dir));
  return parts.digest("base64");
}

function cached(base: string, files: string[], path: string): Listing | undefined {
  if (!existsSync(path)) return;
  try {
    const { checksum, ...table } = json(path);
    if (checksum !== hash(JSON.stringify(table))) return;
    if (table.digest === fingerprint(base, files, table.dependencies)) return unpack(table);
  } catch {
    return;
  }
}

async function build(base: string, files: string[]) {
  const { API } = await import("typescript/async");
  const { programFor } = await import("./program.ts");
  const { NodeError, readNode } = await import("./index.ts");
  const { shaderNode } = await import("./shader.ts");
  const root = resolve(base, "libraries"), entries: Listing["entries"] = Object.create(null);
  const byPath = new Map<string, Omit<Entry, "signature"> & { key: string }>();
  const generated: Record<string, string> = Object.create(null);
  const descriptions = new Map<string, (signature: NodeSignature) => void>();
  const kinds = new Set<string>();
  function add(file: string, kind: string, source?: string, preset?: string) {
    const path = resolve(base, file), local = keyOf(base, path);
    const key = local.startsWith("src/shot/") ? local : keyOf(root, path);
    if (key.startsWith("../") || kinds.has(kind) || byPath.has(path) || !script.test(key) || source && existsSync(path))
      throw new Error("Invalid or repeated library entry " + kind + " in " + file);
    kinds.add(kind);
    const digest = hash(source ?? readFileSync(path));
    if (source) generated[path] = source;
    byPath.set(path, { key, kind, digest, ...source && { source, preset } });
  }
  for (const file of files) {
    const path = resolve(base, file);
    if (file === "src/shot/stage.json") {
      const modules = new Set<string>();
      for (const states of Object.values<Record<string, { module?: string }>>(json(path))) {
        for (const { module } of Object.values(states)) if (module) modules.add(module);
      }
      for (const module of modules) add(module, module);
    } else if (/^libraries\/[^/]+\/package\.json$/.test(file)) {
      const { name, gemma } = json(path);
      for (const [id, entry] of Object.entries<string>(gemma?.nodes ?? {})) add(resolve(dirname(path), entry), name + "#" + id);
    } else if (/\/nodes\/[^/]+\.[cm]?[jt]s$/.test(file) && !file.endsWith(".d.ts")) {
      add(file, file.slice("libraries/".length).replace(script, ""));
    } else if (/^libraries\/graphics\/variants\/shader\/[^/]+\/setup\.json$/.test(file)) {
      const data = json(path), source = data.nodes?.[data.main]?.values?.source;
      if (typeof source !== "string") throw new Error(file + " needs a shader source.");
      const id = "shader-" + file.split("/").at(-2)!.toLowerCase().replace(/[^a-z0-9]+/g, "-");
      const { code, describe } = shaderNode(source, data.description, data.tags);
      const name = resolve(root, "graphics", id + ".ts");
      add(name, "@gemma/graphics#" + id, code, keyOf(root, path));
      descriptions.set(name, describe);
    }
  }
  const api = new API();
  try {
    const paths = [...byPath.keys()];
    const { program, checker, source } = await programFor(api, base, paths, generated);
    const signatures = await Promise.allSettled(paths.map(async path => readNode(await source(path), checker)));
    for (const [i, path] of paths.entries()) {
      const result = signatures[i];
      if (result.status === "rejected") {
        const error = result.reason;
        if (error instanceof NodeError) throw new Error(error.file + ":" + error.line + ":" + error.column + " " + error.message);
        throw error;
      }
      const { key, ...entry } = byPath.get(path)!;
      descriptions.get(path)?.(result.value);
      entries[key] = { ...entry, signature: result.value };
    }
    const pathsRead = new Set<string>();
    for (const path of await program.getSourceFileNames()) {
      const name = keyOf(base, path);
      if (!name.startsWith("node_modules/")) continue;
      pathsRead.add(name);
      for (let dir = dirname(path); dir !== base; dir = dirname(dir)) {
        const manifest = join(dir, "package.json");
        if (existsSync(manifest)) { pathsRead.add(keyOf(base, manifest)); break; }
      }
    }
    return { entries, dependencies: [...pathsRead].sort() };
  } finally {
    await api.close();
  }
}

export async function prepare(base: string, to: string): Promise<Listing> {
  base = resolve(base);
  const files = sources(base), hit = cached(base, files, to);
  if (hit) return hit;
  const before = fingerprint(base, files, []);
  const { entries, dependencies } = await build(base, files);
  if (before !== fingerprint(base, sources(base), [])) throw new Error("The libraries changed while reading the node types. Try again.");
  const listing = { digest: fingerprint(base, files, dependencies), dependencies, entries };
  const temp = to + "." + process.pid;
  mkdirSync(dirname(to), { recursive: true });
  try {
    const table = pack(listing);
    writeFileSync(temp, JSON.stringify({ ...table, checksum: hash(JSON.stringify(table)) }));
    renameSync(temp, to);
  } finally {
    rmSync(temp, { force: true });
  }
  return listing;
}

if (import.meta.main) {
  const [, , base = ".", out = join(base, "target/signatures.json")] = process.argv;
  await prepare(base, out);
}
