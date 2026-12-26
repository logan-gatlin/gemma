import * as shipped from "../libraries/core/index.ts";
import addresses from "./addresses.ts";
import background from "./background.ts";
import cameras from "./cameras.ts";
import cards from "./cards.ts";
import clock from "./clock.ts";
import doors from "./doors.ts";
import envoy from "./envoy.ts";
import film from "./film.ts";
import helper from "./helper.ts";
import io from "./io.ts";
import items from "./items.ts";
import kinds from "./kinds.ts";
import late from "./late.ts";
import lists from "./lists.ts";
import live from "./live.ts";
import media from "./media.ts";
import nodes from "./nodes.ts";
import office from "./office.ts" with { type: "text" };
import pace from "./pace.ts";
import pages from "./pages.ts";
import pictures from "./pictures.ts";
import rows from "./rows.ts";
import saver from "./saver.ts";
import schemes from "./schemes.ts";
import makeSharing from "./sharing.ts";
import simulation from "./simulation.ts";
import sound from "./sound.ts";
import steps from "./steps.ts";
import telling from "./telling.ts";
import toolkit from "./ui.ts";
import values from "./values.ts";
import type { Place } from "../libraries/graphics/shared.ts";
import type { Call, Cards, Clocks, Disk, Dispatch, Given, Graphics, Office, Order, Probe, Registering, Reply, Spawned, Toolkit, Watch } from "./types.ts";
import { dlopen } from "bun:ffi";
import { deserialize, serialize } from "bun:jsc";
import { AsyncLocalStorage } from "node:async_hooks";
import { constants, existsSync, openSync, promises, readdirSync, readFileSync, readlinkSync, readSync, realpathSync, statSync, writeSync } from "node:fs";
import { setPriority, tmpdir, totalmem } from "node:os";
import { dirname, extname, isAbsolute, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { Script } from "node:vm";

interface Source { readonly contents: string; readonly loader: "ts" | "tsx" | "jsx" | "js" }
interface Shelved { readonly path: string; readonly module: Source }
interface Loaded { readonly default: unknown }
interface Setup extends Pick<Given, "defaultHz" | "mute" | "programs"> {
  readonly timeout: number | null; readonly file: string; readonly libraries: string | null; readonly linked: string | null; readonly apart: boolean; readonly prelude: string; readonly overlay: readonly [file: string, source: string] | null;
  ui: string | null;
}
type Init = Call<"init", [setup: Setup]>;
type Own = Init | Call<"profile", [on: boolean]> | Call<"waits"> | Call<"aside", [aside: boolean]> | Call<"move", [from: string, to: string]> | Call<"installUi", [ui: string | null]> | Call<"run", [time: number | null]>;
type Request = Own | Exclude<Order, { readonly 0: Own[0] }>;
type Result = string | ArrayBufferView | { readonly json: string; readonly blocks: readonly (ArrayBufferView | Place)[] } | null | undefined;
interface Started { readonly port: MessagePort; readonly flag: Int32Array; readonly code: Int32Array; readonly id: Int32Array; readonly rests: Int32Array; readonly requests: readonly (Init | Registering)[] }

const wall = performance.now.bind(performance);
const write = responses();
const native = globalThis.console;
let desk: Console | undefined;
Object.defineProperty(globalThis, "console", {
  configurable: true,
  get: () => desk ??= quiet(new native.Console(process.stderr) as Console),
  set: value => { desk = value; },
});

function quiet(console: Console) {
  for (const name of ["time", "timeLog", "timeEnd"] as const) {
    const measure = console[name] as (...args: unknown[]) => void;
    console[name] = (...args: unknown[]) => clocks ? clocks.outside(() => measure.apply(console, args)) : measure.apply(console, args);
  }
  return console;
}

function responses(): (data: string | Uint8Array) => unknown {
  if (Bun.isMainThread && process.platform !== "win32") try {
    const libcs: Partial<Record<NodeJS.Platform, string>> = { darwin: "libSystem.B.dylib", freebsd: "libc.so.7" }, libc = libcs[process.platform] ?? "libc.so.6";
    const { dup2 } = dlopen(libc, { dup2: { args: ["i32", "i32"], returns: "i32" } }).symbols;
    const pipe = openSync("/dev/fd/1", constants.O_WRONLY);
    if (dup2(2, 1) !== 1) throw Error("dup2 failed");
    return data => {
      const bytes = typeof data === "string" ? Buffer.from(data) : data;
      try {
        for (let at = 0; at < bytes.length;)
          at += writeSync(pipe, bytes, at, Math.min(bytes.length - at, 32_768));
      } catch (error) {
        if (troubleOf(error).code !== "EPIPE") throw error;
      }
    };
  } catch (error) {
    console.error("Native output can stop the engine: " + error);
  }
  const write = process.stdout.write.bind(process.stdout);
  process.stdout.write = process.stderr.write.bind(process.stderr);
  return write;
}

let entry: Shelved | null = null, ours = false, overlay: Shelved | undefined;
function moduleSource(path: string, source: string): Source {
  const ext = extname(path).slice(1);
  const loader = ext === "jsx" || ext === "tsx" ? ext : ext.endsWith("ts") ? "ts" : "js";
  return { contents: source, loader };
}
let sequence = 0;

const LIBRARY = /^(?:@gemma|(?:\.\.\/)+libraries)\/(?!core$)([^/]+)(\/.+)?$/;
let libraries: string | null = null, linked: string | null = null, apart = false, resolving = false;
function near(path: string, dir: string) {
  const found = Bun.resolveSync(path, dir);
  if (linked && found.startsWith(linked + sep)) throw Error(`Cannot find module "${path}"`);
  return found;
}
function builtIn(path: string) {
  const [, name = "", file] = path.match(LIBRARY) ?? [];
  const dir = join(libraries ?? "", name);
  const { exports } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as { readonly exports?: string | Record<string, unknown> };
  const key = file ? "." + file : ".";
  const target = typeof exports === "string" ? key === "." && exports : exports?.[key];
  return Bun.resolveSync(typeof target === "string" ? target : key, dir);
}
const graphics: Graphics = file => require(builtIn("@gemma/graphics/" + file));

Bun.plugin({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^@gemma\/core$/ }, () => {
      if (ours) return { path: "core", namespace: "gemma" };
    });
    build.onResolve({ filter: LIBRARY }, ({ path, importer }) => {
      if (!libraries || resolving) return;
      const from = importer.startsWith("gemma:") ? importer.slice(6) : importer;
      const dir = isAbsolute(from) && !from.startsWith("///node-") ? dirname(from) : place;
      const ways = [() => near(path, dir), () => builtIn(path)];
      const [first, second] = apart ? ways.reverse() : ways;
      resolving = true;
      try { return { path: first() }; }
      catch (error) {
        try { return { path: second() }; }
        catch { throw error; }
      } finally { resolving = false; }
    });
    build.onLoad({ filter: /.*/, namespace: "gemma" }, ({ path }) => {
      if (path === "core") return { exports: shipped, loader: "object" };
      if (path !== entry?.path) throw Error("Unknown Gemma module " + path);
      return entry.module;
    });
    const drives = process.platform === "win32" ? [..."ABDEFGHIJKLMNOPQRSTUVWXYZ"] : [];
    for (const drive of ["", ...drives]) {
      const read = (filter: RegExp, load: (path: string) => Source | undefined) => build.onLoad({ filter, namespace: drive || "file" }, ({ path }) => load(drive ? drive + ":" + path : path));
      read(/\?gemma=\d+$/, path => {
        if (path === entry?.path) return entry.module;
      });
      read(/\.[cm]?[jt]sx?$/, path => {
        if (path === overlay?.path) return overlay.module;
      });
    }
    build.onResolve({ filter: /.*/ }, ({ path, importer, namespace }) => {
      if (namespace !== "gemma") return;
      const dir = importer.startsWith("gemma:///node-") ? place : dirname(importer.slice(6));
      return { path: Bun.resolveSync(path, dir) };
    });
  },
});

async function load(source: string, origin?: string | null): Promise<Loaded> {
  const suffix = ++sequence;
  const path = origin ? resolve(origin) + "?gemma=" + suffix : "///node-" + suffix + ".ts";
  entry = { path, module: moduleSource(origin ?? path, source) };
  try {
    return await import(origin && existsSync(origin) ? path : "gemma:" + path);
  } finally {
    entry = null;
  }
}

let dispatch: Dispatch, clocks: Clocks, compiled: ((time: number | null) => string) | null, budget: number, callback: (() => unknown) | null, setup: Init, sharing: ReturnType<typeof makeSharing>, sheet: ReturnType<typeof sharing.makeSheet>;
const loans: Place[] = [];
const probe: Probe = {
  on: false,
  nodes: new Map(),
  counted: 0,
  now: () => wall() - probe.counted,
  add(stage, id, start) {
    const ms = probe.now() - start;
    probe.counted += ms;
    probe.count(stage, id, ms);
  },
  count(stage, id, ms) {
    const key = stage + "\0" + id;
    const entry = this.nodes.get(key);
    if (!entry) { this.nodes.set(key, [stage, id, 1, ms, ms]); return; }
    entry[2]++;
    entry[3] += ms;
    if (ms > entry[4]) entry[4] = ms;
  },
};
function report(operation: string, start: number) {
  if (!probe.on || operation === "profile") return;
  const ms = wall() - start;
  write("p" + JSON.stringify([operation, ms, [...probe.nodes.values()]]) + "\n");
  probe.nodes.clear();
}
const stampOf = (about: { readonly mtimeMs: number; readonly ctimeMs: number; readonly size: number; readonly ino: number } | null | undefined) => about ? [about.mtimeMs, about.ctimeMs, about.size, about.ino].join() : "";
const disk: Disk = {
  stamp(path) {
    try { return stampOf(statSync(path)); } catch { return ""; }
  },
  look: path => promises.stat(path).then(stampOf, () => ""),
};
const NEARLY = 0.9, starved = starvation();
const watch: Watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit, starved: 0, rested: 0, awaited: null, starving: () => starving(others), beat: heartbeat(), waits: null, rests() {}, hear() {}, again: () => {} };
const invoke = new Script("globalThis[Symbol.for('gemma.invoke')]()", { filename: "invoke.js" });
Object.defineProperty(globalThis, Symbol.for("gemma.invoke"), { value: () => callback?.() });

function starvation() {
  if (process.platform !== "linux") return () => 0;
  const path = "/proc/thread-self/schedstat", text = Buffer.alloc(64);
  let file: number | undefined;
  const kept = () => text.toString("latin1", 0, readSync(file ??= openSync(path, "r"), text, 0, 64, 0));
  const read = Bun.isMainThread ? kept : () => readFileSync(path, "latin1");
  return () => {
    try {
      return Number(read().split(" ")[1]) / 1e6;
    } catch {
      return 0;
    }
  };
}

function timesOf(thread: string | number) {
  try {
    const [stat, times] = ["stat", "schedstat"].map(name => readFileSync(`/proc/self/task/${thread}/${name}`, "latin1"));
    const [ran, late, turns] = times.split(" ").map(Number);
    return { ran: ran / 1e6, late: late / 1e6, turns, ready: stat[stat.lastIndexOf(")") + 2] === "R" };
  } catch {
    return { ran: 0, late: 0, turns: 0, ready: false };
  }
}

function others() {
  try {
    const own = readlinkSync("/proc/thread-self").split("/").at(-1);
    return readdirSync("/proc/self/task").filter(id => id !== own);
  } catch {
    return [];
  }
}

function starving(threads: () => readonly (string | number)[]) {
  const look = () => new Map(threads().map(id => [id, timesOf(id)]));
  let old = look(), then = wall();
  return () => {
    const times = look(), now = wall();
    const starved = times.entries().map(([id, { ran, late, turns, ready }]) => {
      const last = old.get(id) ?? { ran: 0, late: 0, turns: 0 };
      return ready && turns === last.turns ? now - then - (ran - last.ran) : late - last.late;
    });
    const most = Math.max(0, ...starved);
    [old, then] = [times, now];
    return most;
  };
}

function limit<T>(fn: () => T, timeout = budget, again = watch.again): T {
  if (!timeout) return fn();
  for (let wait = timeout;;) {
    const start = wall(), before = starved();
    callback = fn;
    Object.assign(watch, { rested: 0, awaited: null });
    try { return invoke.runInThisContext({ timeout: Math.ceil(wait) }); }
    catch (error) {
      if (!tookTooLong(error)) throw error;
      clocks.inside();
      watch.starved = starved() - before + watch.rested + (watch.awaited?.() ?? 0);
      const passed = wall() - start, had = passed - watch.starved;
      if (had >= NEARLY * timeout) throw error;
      wait = Math.min(4 * wait, Math.max(1.25 * wait, timeout * passed / Math.max(had, 1)));
      watch.beat(undefined, Math.ceil(wait));
      again();
    } finally { callback = null; }
  }
}

function heartbeat(): Watch["beat"] {
  const path = process.argv.at(-1);
  if (!Bun.isMainThread || !path?.endsWith(".beat")) return () => {};
  try {
    const cells = new Uint32Array(Bun.mmap(path, { shared: true }).buffer, 0, 3);
    return (node = cells[1], wait = cells[2]) => {
      cells[1] = node;
      cells[2] = wait;
      cells[0]++;
    };
  } catch {
    const cells = new Uint32Array(3), file = openSync(path, "r+");
    return (node = cells[1], wait = cells[2]) => {
      cells[1] = node;
      cells[2] = wait;
      cells[0]++;
      writeSync(file, cells, 0, 12, 0);
    };
  }
}

function run<T>(fn: () => T, own = false) {
  watch.limited = own && !!budget;
  try {
    return own ? fn() : limit(fn);
  } finally {
    watch.node = null;
    watch.limited = false;
    watch.beat(0, 0);
    clocks.leave();
  }
}

function helperAt(url: string | URL) {
  const core = ours ? libraries && join(libraries, "core", "index.ts") : Bun.resolveSync("@gemma/core", place);
  const plugin = `Bun.plugin({ name: "gemma", setup(build) { build.onResolve({ filter: /^@gemma\\/core(\\/|$)/ }, ({ path }) => ({ path: path === "@gemma/core" ? ${JSON.stringify(core)} : ${JSON.stringify(core && dirname(core))} + path.slice(11) })); } });`;
  return new Worker(url, { preload: core ? ["data:text/javascript," + encodeURIComponent(plugin)] : [] });
}

const helpers = new Map<string, Worker>();
function connect({ connect: url, port }: Reply) {
  if (!url || !port) return;
  let worker = helpers.get(url);
  if (!worker) {
    helpers.set(url, worker = helperAt(url));
    worker.addEventListener("close", () => helpers.delete(url));
    worker.unref();
  }
  worker.postMessage({ port }, [port]);
}

function openOffice(): Office {
  const { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const worker = new Worker(URL.createObjectURL(new Blob([office], { type: "application/typescript" })), { smol: true }), { port1: port, port2 } = new MessageChannel(), bell = new Int32Array(new SharedArrayBuffer(4));
  let heard = 0, taken = 0;
  worker.unref();
  worker.postMessage({ port: port2, bell }, [port2]);
  return {
    has: existsSync,
    post: (...order: readonly unknown[]) => port.postMessage(order),
    *news() {
      heard = Atomics.load(bell, 0);
      for (let next; taken !== heard && (next = receiveMessageOnPort(port));) {
        taken = taken + 1 | 0;
        yield next.message;
      }
    },
    pause: (patience: number) => Atomics.wait(bell, 0, heard, patience),
  };
}

const FREE = 0, NATIVE = 1, ENDED = 2, ALIVE = 100;
function spawn(requests: readonly Registering[], closed: () => void): Spawned {
  const { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const worker = new Worker(setup[1].file);
  const { port1: port, port2 } = new MessageChannel();
  const flag = new Int32Array(new SharedArrayBuffer(8));
  const code = new Int32Array(new SharedArrayBuffer(4)), id = new Int32Array(new SharedArrayBuffer(4)), rests = new Int32Array(new SharedArrayBuffer(4));
  worker.addEventListener("close", closed);
  worker.postMessage({ port: port2, flag, code, id, rests, requests: [setup, ...requests] }, [port2]);
  return {
    port, flag, connect,
    native: () => Atomics.load(code, 0) === NATIVE,
    waits: () => Atomics.load(rests, 0) > 0,
    starved: () => starving(() => [Atomics.load(id, 0)]),
    take() {
      for (let next; (next = receiveMessageOnPort(port));) {
        const { message }: { readonly message: Reply } = next;
        if (message.connect) connect(message);
        else if (message.waits !== undefined) watch.waits?.(message.waits);
        else return message;
      }
    },
    tell(message) {
      port.postMessage(message);
      Atomics.add(flag, 1, 1);
      Atomics.notify(flag, 1);
    },
    stop() {
      if (Atomics.compareExchange(code, 0, FREE, ENDED) === NATIVE) return port.postMessage("end");
      port.close();
      worker.terminate();
    },
  };
}

async function handle(request: Request): Promise<Result> {
  const [op, arg, value, extra] = request;
  switch (op) {
    case "profile":
      probe.on = arg;
      probe.nodes.clear();
      return;
    case "init": {
      watch.beat(0);
      setup = request;
      budget = watch.budget = arg.timeout ?? 0;
      ({ libraries, linked, apart } = arg);
      if (arg.overlay) {
        const [file, source] = arg.overlay;
        overlay = { path: resolve(file), module: moduleSource(file, source) };
      }
      clocks = clock(AsyncLocalStorage);
      sharing = makeSharing();
      sheet = sharing.makeSheet(path => write("s" + JSON.stringify(path) + "\n"));
      let core: string | undefined;
      if (!apart) try { core = near("@gemma/core", place); } catch {}
      if (!core) {
        ours = true;
        core = "gemma:core";
      }
      const api = await import(core);
      Object.defineProperty(globalThis, Symbol.for("gemma.core"), { value: api });
      new Script(new Bun.Transpiler({ loader: "ts" }).transformSync(arg.prelude), { filename: "prelude.ts" }).runInThisContext();
      dispatch = nodes({
        make: { values, kinds, late, media, steps, cards, simulation, io, background, items, sound, helper, addresses, envoy, schemes, film, live, saver, doors, pace, pages, cameras, rows, pictures: pictures(totalmem() / 4) },
        core: api, weaver, lists: lists(weaver), toolkit, toolkitText, watch, serialize, deserialize, probe, clocks, sharing, sheet, graphics, ...told, resolve: placeOf, disk, defaultHz: arg.defaultHz, mute: arg.mute, programs: arg.programs, office: openOffice, calm: !budget, spawn: Bun.isMainThread && spawn,
      });
      const own = await built(arg.ui);
      run(() => dispatch(["installUi", own, !!budget]));
      if (overlay) {
        if (existsSync(overlay.path)) await import(overlay.path);
        else await load(overlay.module.contents, overlay.path);
      }
      return JSON.stringify(core);
    }
    case "waits":
      watch.waits = waits => write("w" + waits + "\n");
      return;
    case "aside":
      process.chdir(arg ? tmpdir() : place);
      return;
    case "move":
      moves.push([arg, value]);
      process.chdir(place = moved(place, arg, value));
      return dispatch([op, path => moved(path, arg, value), arg, value]) as Result;
    case "installUi": {
      const own = await built(arg);
      run(() => dispatch([op, own]));
      setup[1].ui = arg;
      return;
    }
    case "register": {
      dispatch(["clearDefinition"]);
      const module = await load(value, extra);
      return run(() => dispatch(request as Order, module as Parameters<Dispatch>[1])) as Result;
    }
    case "compile":
      compiled = run(() => dispatch(request as Order)) as typeof compiled;
      return;
    case "run": {
      const make = compiled;
      if (!make) throw Error("No graph is compiled");
      return run(() => make(arg));
    }
    case "clearBuffers":
      compiled = null;
      break;
  }
  const own = ["advance", "play", "refresh", "draw", "buffer", "filmed", "picture", "paintSnapshot", "paintAhead", "windows"].includes(op);
  return run(() => dispatch(request as Order), own) as Result;
}

const placeOf = (path: string) => resolve(place, /^\s*file:\/\//i.test(path) ? fileURLToPath(path.trim()) : path);

let home: string | undefined, place = process.cwd();
const here = () => home ??= setup ? dirname(dirname(realpathSync(setup[1].file))) + sep : "[eval]";
const weaver: Given["weaver"] = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F };
const told = telling({ budget: () => budget, here }), { moves, moved, troubleOf, tookTooLong, explain, Retold } = told;

const inFunction = (text: string) => `export default function (currentMotion\n) {\n${text}\n}\n`;
async function built(text: string | null): Promise<Parameters<Cards["installUi"]>[0]> {
  if (!text) return undefined;
  try {
    return { text, build: (await load(inFunction(text), join(here(), "src", "ui.ts"))).default as (motion: () => object) => Toolkit };
  } catch (error) {
    const [, ...files] = text.split(/^\/\/ @gemma-ui (.*)\n/m), scan = new Bun.Transpiler({ loader: "ts" });
    for (let i = 0; i < files.length; i += 2) try {
      scan.transformSync(inFunction(files[i + 1]));
    } catch (fault) {
      const known = fault as Partial<BuildMessage & AggregateError>, { message, position }: Partial<BuildMessage> = known.errors?.[0] ?? known;
      throw new Retold(`${message}\n    at ui/${files[i]}:${(position?.line ?? 0) - 2}:${position?.column}`);
    }
    throw error;
  }
}

function toolkitText() {
  const { sources, sourcesContent } = JSON.parse(readFileSync(setup[1].file + ".map", "utf8")) as { readonly sources: readonly string[]; readonly sourcesContent: readonly string[] };
  return sourcesContent[sources.findIndex(name => name.endsWith("/ui.ts"))].split("\n").slice(2).join("\n");
}

async function* requests() {
  const parts: Uint8Array[] = [], blocks: (Uint8Array | null)[] = [];
  let lent = 0;
  for await (let chunk of Bun.stdin.stream()) {
    while (chunk.length) {
      const end = chunk.indexOf(10);
      parts.push(end < 0 ? chunk : chunk.subarray(0, end));
      if (end < 0) break;
      chunk = chunk.subarray(end + 1);
      const line = Buffer.concat(parts.splice(0)).toString();
      if (line[0] === "s") lent = sharing.open(JSON.parse(line.slice(1)));
      else if (line[0] === "m") {
        const [at, size] = JSON.parse(line.slice(1));
        blocks.push(sharing.read({ file: lent, at, size }));
      } else yield [line, blocks.splice(0)] as const;
    }
  }
}

const readable = (json: string) => !json.includes("\\ud") ? json
  : json.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/g, found => found === "\\\\" ? found : "\\ufffd");

function send(kind: string, block: ArrayBufferView | Place) {
  const place = ArrayBuffer.isView(block) ? sheet.put(block) : block;
  if (place !== block) loans.push(place);
  write(kind + "[" + place.at + "," + place.size + "]\n");
}

async function serve() {
  if (process.env.GEMMA_STAYS) for (const sign of ["SIGTERM", "SIGINT", "SIGHUP"]) process.on(sign, () => {});
  Reflect.set(globalThis, Symbol.for("gemma.connect"), helperAt);
  for await (const [line, blocks] of requests()) {
    const start = wall();
    let operation = "?";
    loans.splice(0).forEach(place => sheet.give(place));
    try {
      const request = JSON.parse(line) as [operation: string, ...given: unknown[]];
      if (blocks.length) request.push(blocks);
      operation = request[0];
      const result = await handle(request as readonly unknown[] as Request);
      report(operation, start);
      if (ArrayBuffer.isView(result)) {
        send(result instanceof Float32Array ? "f" : "b", result);
      } else {
        const { json, blocks } = typeof result === "object" && result ? result : { json: result ?? "null", blocks: [] };
        for (const block of blocks) send("m", block);
        write("j" + readable(json) + "\n");
      }
    } catch (error) {
      report(operation, start);
      write("e" + readable(JSON.stringify(explain(error))) + "\n");
    }
  }
  const lives = () => write("x\n");
  lives();
  setInterval(lives, ALIVE);
  await dispatch?.(["shutdown"]);
  process.exit(0);
}

function watchNative(code: Int32Array) {
  const enter = () => {
    if (Atomics.compareExchange(code, 0, FREE, NATIVE) === ENDED) Atomics.wait(code, 0, ENDED);
  };
  const guard = (owner: object, name: string, trap: "apply" | "construct") => {
    const run = Reflect[trap] as (...args: unknown[]) => unknown;
    Reflect.set(owner, name, new Proxy(Reflect.get(owner, name), { [trap](...args: unknown[]) { enter(); return run(...args); } }));
  };
  guard(process, "dlopen", "apply");
  guard(globalThis, "Worker", "construct");
  guard(process.getBuiltinModule("node:worker_threads"), "Worker", "construct");
}

async function serveThread() {
  const { data } = await new Promise<MessageEvent<Started>>(resolve => addEventListener("message", resolve, { once: true }));
  const { port, flag, code, id, rests, requests } = data;
  watchNative(code);
  const reply = (message: Reply, transfer: readonly object[] = []) => {
    port.postMessage(message, transfer as ArrayBuffer[]);
    Atomics.store(flag, 0, 1);
    Atomics.notify(flag, 0);
  };
  const waits = (waits: boolean) => reply({ waits });
  watch.rests = on => { Atomics.add(rests, 0, on ? 1 : -1); };
  watch.hear = heard => { watch.waits = heard ? waits : null; };
  process.on("exit", code => reply({ error: "The thread of the node ended with code " + code, fatal: true }));
  Reflect.set(globalThis, Symbol.for("gemma.connect"), (url: string | URL) => {
    const { port1, port2 } = new MessageChannel();
    reply({ connect: String(url), port: port2 }, [port2]);
    return port1;
  });
  if (process.platform === "linux") try {
    Atomics.store(id, 0, Number(readlinkSync("/proc/thread-self").split("/").at(-1)));
    setPriority(10);
  } catch {}
  try {
    for (const request of requests) await handle(request);
    dispatch(["serve", port, reply, flag]);
  } catch (error) {
    port.onmessage = () => reply({ error: explain(error), fatal: true });
  }
}

(Bun.isMainThread ? serve : serveThread)();
