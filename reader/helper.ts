import { readdirSync, readFileSync, realpathSync, statSync } from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { API, type Diagnostic, type Project, type Snapshot } from "typescript/async";
import { type FileSystemCallbacks, serverFS } from "typescript/fs";
import { SyntaxKind, isCallExpression, isIdentifier, isStringLiteralLikeNode, type Node, type StringLiteralLikeNode } from "typescript/ast";
import { NodeError, readNode } from "./index.ts";
import type { NodeSignature } from "../src/signatures.ts";

interface Request {
  revision: number;
  entries: string[];
  files: Record<string, string>;
  edits: string[] | null;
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
const folders = new Map<string, string[]>();
const importable = /\.(?:[cm]?[jt]s|[jt]sx|json)$/;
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
  directoryExists: observe, fileExists: observe, stat: observe,
  getAccessibleEntries(name) {
    if (trusted(keyOf(name))) return os;
    const folder = absolute(name);
    if (!folders.has(folder)) {
      try {
        folders.set(folder, readdirSync(folder, { withFileTypes: true }).filter(entry => !entry.isFile() || importable.test(entry.name)).map(entry => entry.name));
      } catch {
        folders.set(folder, []);
      }
    }
    return os;
  },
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
  const bundled = keyOf(base) !== keyOf(types) && keyOf(realpathSync.native(base)) === keyOf(types);
  const declaration = (file: string) => bundled && file.startsWith(base + sep) ? join(types, file.slice(base.length + 1)) : file;
  const paths = Object.fromEntries(Object.entries(project.options.paths ?? {}).map(([name, files]) =>
    [name, files.map(file => declaration(resolve(base, file)))]));
  for (const [key, values] of Object.entries(defaults.options.paths ?? {})) {
    if (!Object.hasOwn(paths, key) || key === "@gemma/core") paths[key] = values.map(file => resolve(types, file));
  }
  paths["@gemma/core/*"] = [join(core, "*")];
  const compilerOptions = { ...defaults.options, ...project.options, paths, noEmit: true, strict: true, strictNullChecks: true, noImplicitAny: true };
  const declared = project.fileNames.filter(file => /\.d\.[cm]?ts$/i.test(file)).map(file => declaration(absolute(file)));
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

function computed(node: Node): true | undefined {
  if (isCallExpression(node)) {
    const fn = node.expression, path = node.arguments[0];
    if ((fn.kind === SyntaxKind.ImportKeyword || isIdentifier(fn) && fn.text === "require") && (!path || !isStringLiteralLikeNode(path))) return true;
  }
  return node.forEachChild(computed);
}

async function inspect({ program, checker }: Project, entries: string[], results: Record<string, Answer>, users: Map<string, string[]>) {
  const diagnostics = [...await program.getSyntacticDiagnostics(), ...await program.getSemanticDiagnostics()];
  const errors = new Map<string, string>();
  for (const error of diagnostics) {
    if (!error.fileName) continue;
    const name = keyOf(error.fileName);
    if (!errors.has(name)) errors.set(name, explain(error));
  }
  const imports = new Map<string, Promise<string[]>>();
  let uncertain = false;
  async function imported(path: string) {
    const source = await program.getSourceFile(path);
    const files: string[] = [];
    if (!source || computed(source)) uncertain = true;
    for (const node of source?.imports ?? []) {
      const name = node as StringLiteralLikeNode;
      if (name.text.startsWith("node:")) continue;
      const item = await program.getResolvedModuleFromModuleSpecifier(name, path);
      if (!item) {
        uncertain = true;
        continue;
      }
      if (keyOf(item.resolvedFileName).startsWith(declarations)) continue;
      const file = absolute(item.resolvedFileName);
      if (/\.d\.[cm]?ts$/i.test(file) && !/[\\/]node_modules[\\/]/.test(file)) uncertain = true;
      files.push(file);
      const parents = users.get(file) ?? [];
      parents.push(absolute(path));
      users.set(file, parents);
    }
    return files;
  }
  async function failure(path: string, seen = new Set<string>()): Promise<string | undefined> {
    const key = keyOf(path);
    if (seen.has(key)) return;
    seen.add(key);
    if (errors.has(key)) return errors.get(key);
    let files = imports.get(key);
    if (!files) imports.set(key, files = imported(path));
    for (const file of await files) {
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
  return uncertain;
}

async function check(request: Request): Promise<object> {
  fullPaths.clear();
  const { revision, edits } = request, entries = request.entries.map(absolute);
  const files = Object.fromEntries(Object.entries(request.files).map(([path, text]) => [absolute(path), text]));
  const key = JSON.stringify(entries);
  const changed = Object.keys(files).filter(path => files[path] !== overlays.get(keyOf(path)));
  const next = new Map(Object.entries(files).map(([path, text]) => [keyOf(path), text]));
  const removed = overlays.keys().some(path => !next.has(path));
  overlays = next;
  for (const path of overlays.keys()) watched.delete(path);
  const fileSystem = { kind: "layer" as const, files };
  let current: Snapshot;
  const last = previous;
  const full = !last || !edits || removed || roots !== key;
  if (full) {
    roots = key;
    watched.clear();
    folders.clear();
    const grouped = Array.from(Map.groupBy(entries, config));
    const createPrograms = await Promise.all(grouped.map(([path, entries]) => options(path, entries)));
    const snapshot = await api.createSnapshot({ fileSystem, createPrograms, fileNotifications: { invalidateAll: true } });
    groups = grouped.map(([, entries], i) => ({ id: snapshot.operation.createdPrograms[i].id, entries }));
    current = snapshot;
  } else {
    for (const file of edits) watched.delete(keyOf(file));
    current = await last.update({ ensurePrograms: true, fileSystem, fileNotifications: { changed: changed.concat(edits) } });
  }
  if (last && last !== current) await last.dispose();
  previous = current;
  const results: Record<string, Answer> = {};
  const users = new Map<string, string[]>();
  let uncertain = false;
  for (const { id, entries } of groups) {
    const project = current.getProject(id);
    if (!project) throw Error("Could not open the node’s TypeScript project.");
    if (await inspect(project, entries, results, users)) uncertain = true;
  }
  if (!full && uncertain) return check({ ...request, edits: null });
  return { revision, uncertain, results: entries.map(file => results[file]), dependencies: Object.fromEntries(watched.values()), folders: Object.fromEntries(folders), users: Object.fromEntries(users) };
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
