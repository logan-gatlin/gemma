import { readFileSync, realpathSync, statSync } from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { API, type Diagnostic, type Project, type Snapshot } from "typescript/async";
import { type FileSystemCallbacks, serverFS } from "typescript/fs";
import type { StringLiteralLikeNode } from "typescript/ast";
import { NodeError, readNode } from "./index.ts";
import type { NodeSignature } from "../src/signatures.ts";

interface Request {
  revision: number;
  entries: string[];
  files: Record<string, string>;
  reset: boolean;
}
type Answer = { Ok: NodeSignature } | { Err: string };
const windows = process.platform === "win32";
const fullPaths = new Map<string, string>();
function absolute(name: string): string {
  const file = resolve(name);
  if (!windows) return file;
  const known = fullPaths.get(file);
  if (known) return known;
  let full: string;
  try {
    full = realpathSync.native(file);
  } catch {
    const parent = dirname(file);
    full = parent === file ? file : join(absolute(parent), basename(file));
  }
  full = full.replace(/^\\\\\?\\UNC\\/i, "\\\\").replace(/^\\\\\?\\(?=[A-Z]:\\)/i, "");
  fullPaths.set(file, full);
  return full;
}
const keyOf = (name: string) => windows ? absolute(name).toLowerCase() : resolve(name);
const root = absolute(process.argv[2]), types = absolute(process.argv[3]);
const javascript = (file: string) => /\.[cm]?jsx?$/i.test(file);
const hint = "Give execute a JSDoc input type, for example /** @param {{ value: number | null }[]} rows */.";
const shipped = import.meta.main && import.meta.file === "helper.js";
const compiler = shipped ? import.meta.dir : realpathSync(join(dirname(realpathSync(join(import.meta.dir, "../node_modules/typescript"))),
  "@typescript", `typescript-${process.platform}-${process.arch}`, "lib"));
const tsserverPath = join(compiler, process.platform === "win32" ? "tsc.exe" : "tsc");
const home = keyOf(root), declarations = keyOf(types) + sep, runtime = keyOf(compiler) + sep;
const watched = new Map<string, [string, string]>();
const os: typeof serverFS.useOS = serverFS.useOS;
let overlays = new Map<string, string>();
function trusted(key: string) {
  return key.startsWith(declarations) || key.startsWith(runtime) || overlays.has(key);
}
function observe(name: string): typeof serverFS.useOS {
  const key = keyOf(name);
  if (trusted(key)) return os;
  const file = absolute(name);
  const stat = statSync(file, { throwIfNoEntry: false });
  if (!stat?.isFile()) watched.set(key, [file, stat?.isDirectory() ? "directory" : "missing"]);
  else if (!watched.has(key)) watched.set(key, [file, "file"]);
  return os;
}
const fs: FileSystemCallbacks = {
  directoryExists: observe, fileExists: observe, stat: observe, getAccessibleEntries: os,
  realpath: os, writeFile: os, removeFile: os,
  readFile(name): string | typeof serverFS.useOS {
    const key = keyOf(name);
    if (trusted(key)) return overlays.get(key) ?? os;
    const file = absolute(name);
    try {
      const bytes = readFileSync(file);
      watched.set(key, [file, new Bun.CryptoHasher("sha256").update(bytes).digest("base64")]);
      return bytes.toString("utf8");
    } catch {
      observe(name);
      return os;
    }
  },
};
const api = new API({ cwd: import.meta.dir, tsserverPath, fs, runExternalCode: false });
let previous: Snapshot | undefined;
let roots = "";
let groups: { id: Project["id"]; entries: string[] }[] = [];

function config(file: string) {
  const name = javascript(file) ? "jsconfig.json" : "tsconfig.json";
  for (let dir = dirname(file); ; dir = dirname(dir)) {
    const path = join(dir, name);
    observe(path);
    if (statSync(path, { throwIfNoEntry: false })?.isFile()) return path;
    if (keyOf(dir) === home || dirname(dir) === dir) break;
  }
  return join(types, name);
}

async function options(path: string, entries: string[]) {
  const defaults = await api.parseConfigFile(join(types, path.endsWith("jsconfig.json") ? "jsconfig.json" : "tsconfig.json"));
  const project = keyOf(path).startsWith(declarations) ? defaults : await api.parseConfigFile(path);
  const core = join(types, "@gemma/core");
  const base = "pathsBasePath" in project.options && typeof project.options.pathsBasePath === "string"
    ? project.options.pathsBasePath : dirname(path);
  const paths = Object.fromEntries(Object.entries(project.options.paths ?? {}).map(([name, files]) =>
    [name, files.map(file => resolve(base, file))]));
  for (const [key, values] of Object.entries(defaults.options.paths ?? {})) {
    if (!Object.hasOwn(paths, key) || key === "@gemma/core") paths[key] = values.map(file => resolve(types, file));
  }
  paths["@gemma/core/*"] = [join(core, "*")];
  const compilerOptions = { ...defaults.options, ...project.options, paths, noEmit: true, strict: true, strictNullChecks: true, noImplicitAny: true };
  const declared = project.fileNames.filter(file => /\.d\.[cm]?ts$/i.test(file)).map(absolute);
  const rootFiles = [...new Set([join(types, "globals.d.ts"), ...declared, ...entries])];
  return { compilerOptions, rootFiles };
}

function report(file: string, line: number, column: number, message: string) {
  return `${relative(root, absolute(file))}:${line}:${column}: ${message}`;
}
function explain(d: Diagnostic) {
  const start = d.startPosition;
  const message = d.fileName && javascript(d.fileName) && d.code === 7006 ? hint : d.text;
  return d.fileName ? report(d.fileName, (start?.line ?? 0) + 1, (start?.character ?? 0) + 1, message) : message;
}

async function inspect({ program, checker }: Project, entries: string[], results: Record<string, Answer>) {
  const diagnostics = [...await program.getSyntacticDiagnostics(), ...await program.getSemanticDiagnostics()];
  const errors = new Map<string, string>();
  for (const error of diagnostics) {
    if (!error.fileName) continue;
    const name = keyOf(error.fileName);
    if (!errors.has(name)) errors.set(name, explain(error));
  }
  const imports = new Map<string, string[]>();
  async function failure(path: string, seen = new Set<string>()): Promise<string | undefined> {
    if (!errors.size) return;
    const key = keyOf(path);
    if (seen.has(key)) return;
    seen.add(key);
    if (errors.has(key)) return errors.get(key);
    let files = imports.get(key);
    if (!files) {
      const source = await program.getSourceFile(path);
      files = [];
      for (const node of source?.imports ?? []) {
        const item = await program.getResolvedModuleFromModuleSpecifier(node as StringLiteralLikeNode, path);
        if (item && !keyOf(item.resolvedFileName).startsWith(declarations)) files.push(item.resolvedFileName);
      }
      imports.set(key, files);
    }
    for (const file of files) {
      const issue = await failure(file, seen);
      if (issue) return issue;
    }
  }
  async function read(file: string): Promise<Answer> {
    const problem = await failure(file);
    if (problem) return { Err: problem };
    const source = await program.getSourceFile(file);
    if (!source) return { Err: `Cannot read ${file}.` };
    try {
      return { Ok: await readNode(source, checker) };
    } catch (error) {
      if (!(error instanceof NodeError)) throw error;
      return { Err: report(error.file, error.line, error.column, error.message) };
    }
  }
  const answers = await Promise.all(entries.map(read));
  entries.forEach((file, i) => results[file] = answers[i]);
}

async function check(request: Request) {
  fullPaths.clear();
  const { revision, reset } = request, entries = request.entries.map(absolute);
  const files = Object.fromEntries(Object.entries(request.files).map(([path, text]) => [absolute(path), text]));
  const key = JSON.stringify(entries);
  const changed = Object.keys(files).filter(path => files[path] !== overlays.get(keyOf(path)));
  const next = new Map(Object.entries(files).map(([path, text]) => [keyOf(path), text]));
  const removed = overlays.keys().some(path => !next.has(path));
  overlays = next;
  for (const path of overlays.keys()) watched.delete(path);
  const fileSystem = { kind: "layer" as const, files };
  let current: Snapshot;
  if (!previous || reset || removed || roots !== key) {
    roots = key;
    watched.clear();
    const grouped = Array.from(Map.groupBy(entries, config));
    const createPrograms = await Promise.all(grouped.map(([path, entries]) => options(path, entries)));
    const snapshot = await api.createSnapshot({ fileSystem, createPrograms, fileNotifications: { invalidateAll: true } });
    groups = grouped.map(([, entries], i) => ({ id: snapshot.operation.createdPrograms[i].id, entries }));
    current = snapshot;
  } else {
    current = await previous.update({ ensurePrograms: true, fileSystem, fileNotifications: { changed } });
  }
  if (previous && previous !== current) await previous.dispose();
  previous = current;
  const results: Record<string, Answer> = {};
  for (const { id, entries } of groups) {
    const project = current.getProject(id);
    if (!project) throw Error("Could not open the node’s TypeScript project.");
    await inspect(project, entries, results);
  }
  return { revision, results: entries.map(file => results[file]), dependencies: Object.fromEntries(watched.values()) };
}

const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
let idle: ReturnType<typeof setTimeout> | undefined;
try {
  for await (const line of input) {
    clearTimeout(idle);
    console.log(JSON.stringify(await check(JSON.parse(line))));
    idle = setTimeout(() => input.close(), 60_000);
  }
} finally {
  clearTimeout(idle);
  await api.close();
  process.stdin.destroy();
}
