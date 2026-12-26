import * as shipped from "../libraries/core/index.ts";
import background from "./background.js";
import cameras from "./cameras.js";
import cards from "./cards.js";
import clock from "./clock.js";
import doors from "./doors.js";
import film from "./film.js";
import helper from "./helper.js";
import io from "./io.js";
import items from "./items.js";
import kinds from "./kinds.js";
import lists from "./lists.js";
import live from "./live.js";
import media from "./media.js";
import nodes from "./nodes.js";
import office from "./office.js" with { type: "text" };
import pages from "./pages.js";
import pictures from "./pictures.js";
import rows from "./rows.js";
import saver from "./saver.js";
import makeSharing from "./sharing.js";
import simulation from "./simulation.js";
import sound from "./sound.js";
import steps from "./steps.js";
import telling from "./telling.js";
import toolkit from "./ui.ts";
import values from "./values.js";
import { dlopen } from "bun:ffi";
import { deserialize, serialize } from "bun:jsc";
import { AsyncLocalStorage } from "node:async_hooks";
import { constants, existsSync, openSync, promises, readdirSync, readFileSync, readlinkSync, readSync, realpathSync, statSync, writeSync } from "node:fs";
import { setPriority, tmpdir, totalmem } from "node:os";
import { dirname, extname, isAbsolute, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { Script } from "node:vm";

const wall = performance.now.bind(performance);
const write = responses();
const native = globalThis.console;
let desk;
Object.defineProperty(globalThis, "console", {
  configurable: true,
  get: () => desk ??= quiet(new native.Console(process.stderr)),
  set: value => { desk = value; },
});

function quiet(console) {
  for (const name of ["time", "timeLog", "timeEnd"]) {
    const measure = console[name];
    console[name] = (...args) => clocks ? clocks.outside(() => measure.apply(console, args)) : measure.apply(console, args);
  }
  return console;
}

function responses() {
  if (Bun.isMainThread && process.platform !== "win32") try {
    const libc = { darwin: "libSystem.B.dylib", freebsd: "libc.so.7" }[process.platform] ?? "libc.so.6";
    const { dup2 } = dlopen(libc, { dup2: { args: ["i32", "i32"], returns: "i32" } }).symbols;
    const pipe = openSync("/dev/fd/1", constants.O_WRONLY);
    if (dup2(2, 1) !== 1) throw Error("dup2 failed");
    return data => {
      const bytes = typeof data === "string" ? Buffer.from(data) : data;
      try {
        for (let at = 0; at < bytes.length;)
          at += writeSync(pipe, bytes, at, Math.min(bytes.length - at, 32_768));
      } catch (error) {
        if (error.code !== "EPIPE") throw error;
      }
    };
  } catch (error) {
    console.error("Native output can stop the engine: " + error);
  }
  const write = process.stdout.write.bind(process.stdout);
  process.stdout.write = process.stderr.write.bind(process.stderr);
  return write;
}

let entry, ours = false, overlay;
function moduleSource(path, source) {
  const ext = extname(path).slice(1);
  const loader = ["jsx", "tsx"].includes(ext) ? ext : ext.endsWith("ts") ? "ts" : "js";
  return { contents: source, loader };
}
let sequence = 0;

const LIBRARY = /^(?:@gemma|(?:\.\.\/)+libraries)\/(?!core$)([^/]+)(\/.+)?$/;
let libraries, linked, apart = false, resolving = false;
function near(path, dir) {
  const found = Bun.resolveSync(path, dir);
  if (linked && found.startsWith(linked + sep)) throw Error(`Cannot find module "${path}"`);
  return found;
}
function builtIn(path) {
  const [, name, file] = path.match(LIBRARY);
  const dir = join(libraries, name);
  const { exports } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const key = file ? "." + file : ".";
  const target = typeof exports === "string" ? { ".": exports }[key] : exports?.[key];
  return Bun.resolveSync(typeof target === "string" ? target : file ? key : "./index.js", dir);
}
const graphics = file => require(builtIn("@gemma/graphics/" + file));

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
      const read = (filter, load) => build.onLoad({ filter, namespace: drive || "file" }, ({ path }) => load(drive ? drive + ":" + path : path));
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

async function load(source, origin) {
  const suffix = ++sequence;
  const path = origin ? resolve(origin) + "?gemma=" + suffix : "///node-" + suffix + ".ts";
  entry = { path, module: moduleSource(origin ?? path, source) };
  try {
    return await import(origin && existsSync(origin) ? path : "gemma:" + path);
  } finally {
    entry = null;
  }
}

let dispatch, clocks, compiled, budget, callback, setup, sharing, sheet;
const loans = [];
const probe = {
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
function report(operation, start) {
  if (!probe.on || operation === "profile") return;
  const ms = wall() - start;
  write("p" + JSON.stringify([operation, ms, [...probe.nodes.values()]]) + "\n");
  probe.nodes.clear();
}
const stampOf = about => about ? [about.mtimeMs, about.ctimeMs, about.size, about.ino].join() : "";
const disk = {
  stamp(path) {
    try { return stampOf(statSync(path)); } catch { return ""; }
  },
  look: path => promises.stat(path).then(stampOf, () => ""),
};
const NEARLY = 0.9, starved = starvation();
const watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit, starved: 0, rested: 0, awaited: null, starving: () => starving(others), beat: heartbeat(), waits: null, again: () => {} };
const invoke = new Script("globalThis[Symbol.for('gemma.invoke')]()", { filename: "invoke.js" });
Object.defineProperty(globalThis, Symbol.for("gemma.invoke"), { value: () => callback() });

function starvation() {
  if (process.platform !== "linux") return () => 0;
  const path = "/proc/thread-self/schedstat", text = Buffer.alloc(64);
  let file;
  const kept = () => text.latin1Slice(0, readSync(file ??= openSync(path, "r"), text, 0, 64, 0));
  const read = Bun.isMainThread ? kept : () => readFileSync(path, "latin1");
  return () => {
    try {
      return Number(read().split(" ")[1]) / 1e6;
    } catch {
      return 0;
    }
  };
}

function timesOf(thread) {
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

function starving(threads) {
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

function limit(fn, timeout = budget, again = watch.again) {
  if (!timeout) return fn();
  for (let wait = timeout;;) {
    const start = wall(), before = starved();
    callback = fn;
    watch.rested = 0;
    watch.awaited = null;
    try { return invoke.runInThisContext({ timeout: Math.ceil(wait) }); }
    catch (error) {
      if (error?.code !== LATE) throw error;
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

function heartbeat() {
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

function run(fn, own) {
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

function helperAt(url) {
  const core = ours ? libraries && join(libraries, "core", "index.ts") : Bun.resolveSync("@gemma/core", place);
  const plugin = `Bun.plugin({ name: "gemma", setup(build) { build.onResolve({ filter: /^@gemma\\/core$/ }, () => ({ path: ${JSON.stringify(core)} })); } });`;
  return new Worker(url, { preload: core ? ["data:text/javascript," + encodeURIComponent(plugin)] : [] });
}

const helpers = new Map();
function connect({ connect: url, port }) {
  let worker = helpers.get(url);
  if (!worker) {
    helpers.set(url, worker = helperAt(url));
    worker.addEventListener("close", () => helpers.delete(url));
    worker.unref();
  }
  worker.postMessage({ port }, [port]);
}

function openOffice() {
  const { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const worker = new Worker(URL.createObjectURL(new Blob([office])), { smol: true }), { port1: port, port2 } = new MessageChannel(), bell = new Int32Array(new SharedArrayBuffer(4));
  let heard = 0;
  worker.unref();
  worker.postMessage({ port: port2, bell }, [port2]);
  return {
    has: existsSync,
    post: (...order) => port.postMessage(order),
    *news() {
      heard = Atomics.load(bell, 0);
      for (let next; (next = receiveMessageOnPort(port));) yield next.message;
    },
    pause: patience => Atomics.wait(bell, 0, heard, patience),
  };
}

const FREE = 0, NATIVE = 1, ENDED = 2;
function spawn(requests, closed) {
  const { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const worker = new Worker(setup[1].file);
  const { port1: port, port2 } = new MessageChannel();
  const flag = new Int32Array(new SharedArrayBuffer(4));
  const code = new Int32Array(new SharedArrayBuffer(4)), id = new Int32Array(new SharedArrayBuffer(4));
  worker.addEventListener("close", closed);
  worker.postMessage({ port: port2, flag, code, id, requests: [setup, ...requests] }, [port2]);
  return {
    port, flag, connect,
    native: () => Atomics.load(code, 0) === NATIVE,
    starved: () => starving(() => [Atomics.load(id, 0)]),
    take() {
      for (let next; (next = receiveMessageOnPort(port));) {
        const { message } = next;
        if (message.connect) connect(message);
        else if ("waits" in message) watch.waits(message.waits);
        else return message;
      }
    },
    stop() {
      if (Atomics.compareExchange(code, 0, FREE, ENDED) === NATIVE) return port.postMessage("end");
      port.close();
      worker.terminate();
    },
  };
}

async function handle(request) {
  const [op, arg, value, extra] = request;
  switch (op) {
    case "profile":
      probe.on = arg;
      probe.nodes.clear();
      return;
    case "init": {
      watch.beat(0);
      setup = request;
      budget = watch.budget = arg.timeout;
      ({ libraries, linked, apart } = arg);
      if (arg.overlay) {
        const [file, source] = arg.overlay;
        overlay = { path: resolve(file), module: moduleSource(file, source) };
      }
      clocks = clock(AsyncLocalStorage);
      sharing = makeSharing();
      sheet = sharing.makeSheet(path => write("s" + JSON.stringify(path) + "\n"));
      let core;
      try { core = !apart && near("@gemma/core", place); } catch {}
      if (!core) {
        ours = true;
        core = "gemma:core";
      }
      const api = await import(core);
      Object.defineProperty(globalThis, Symbol.for("gemma.core"), { value: api });
      new Script(arg.prelude, { filename: "prelude.js" }).runInThisContext();
      dispatch = nodes({
        make: { values, kinds, media, steps, cards, simulation, io, background, items, sound, helper, film, live, saver, doors, pages, cameras, rows, pictures: pictures(totalmem() / 4) },
        core: api, weaver, lists: lists(weaver, value => api.instruments.numberText(value)), toolkit, toolkitText, watch, serialize, deserialize, probe, clocks, sharing, sheet, explain, graphics, Retold, Refused, seconds, resolve: placeOf, disk, defaultHz: arg.defaultHz, programs: arg.programs, office: openOffice, spawn: Bun.isMainThread && spawn,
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
      return dispatch([op, path => moved(path, arg, value)]);
    case "installUi": {
      const own = await built(arg);
      run(() => dispatch([op, own]));
      setup[1].ui = arg;
      return;
    }
    case "register": {
      dispatch(["clearDefinition"]);
      const module = await load(value, extra);
      return run(() => dispatch(request, module));
    }
    case "compile":
      compiled = run(() => dispatch(request));
      return;
    case "run":
      return run(() => compiled(arg));
    case "clearBuffers":
      compiled = null;
      break;
  }
  const own = ["advance", "play", "refresh", "draw", "buffer", "filmed", "picture", "paintSnapshot", "paintAhead", "windows"].includes(op);
  return run(() => dispatch(request), own);
}

const placeOf = path => resolve(place, /^\s*file:\/\//i.test(path) ? fileURLToPath(path.trim()) : path.trim());

let home, place = process.cwd();
const here = () => home ??= setup ? dirname(dirname(realpathSync(setup[1].file))) + sep : "[eval]";
const weaver = { weave: (names, text) => new Function(...names, text) };
const { LATE, moves, moved, seconds, explain, Retold, Refused } = telling({ budget: () => budget, here });

const inFunction = text => `export default function (currentMotion\n) {\n${text}\n}\n`;
async function built(text) {
  if (!text) return null;
  try {
    return { text, build: (await load(inFunction(text), join(here(), "src", "ui.ts"))).default };
  } catch (error) {
    const [, ...files] = text.split(/^\/\/ @gemma-ui (.*)\n/m), scan = new Bun.Transpiler({ loader: "ts" });
    for (let i = 0; i < files.length; i += 2) try {
      scan.transformSync(inFunction(files[i + 1]));
    } catch (fault) {
      const { message, position } = fault.errors?.[0] ?? fault;
      throw new Retold(`${message}\n    at ui/${files[i]}:${position.line - 2}:${position.column}`);
    }
    throw error;
  }
}

function toolkitText() {
  const { sources, sourcesContent } = JSON.parse(readFileSync(setup[1].file + ".map", "utf8"));
  return sourcesContent[sources.findIndex(name => name.endsWith("/ui.ts"))].split("\n").slice(2).join("\n");
}

async function* requests() {
  const parts = [], blocks = [];
  let lent;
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
      } else yield [line, blocks.splice(0)];
    }
  }
}

const readable = json => !json.includes("\\ud") ? json
  : json.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/g, found => found === "\\\\" ? found : "\\ufffd");

function send(kind, block) {
  const place = ArrayBuffer.isView(block) ? sheet.put(block) : block;
  if (place !== block) loans.push(place);
  write(kind + "[" + place.at + "," + place.size + "]\n");
}

async function serve() {
  if (process.env.GEMMA_STAYS) for (const sign of ["SIGTERM", "SIGINT", "SIGHUP"]) process.on(sign, () => {});
  globalThis[Symbol.for("gemma.connect")] = helperAt;
  for await (const [line, blocks] of requests()) {
    const start = wall();
    let operation = "?";
    loans.splice(0).forEach(place => sheet.give(place));
    try {
      const request = JSON.parse(line);
      if (blocks.length) request.push(blocks);
      operation = request[0];
      const result = await handle(request);
      report(operation, start);
      if (ArrayBuffer.isView(result)) {
        send(result instanceof Float32Array ? "f" : "b", result);
      } else {
        for (const block of result?.blocks ?? []) send("m", block);
        write("j" + readable(result?.json ?? result ?? "null") + "\n");
      }
    } catch (error) {
      report(operation, start);
      write("e" + readable(JSON.stringify(explain(error))) + "\n");
    }
  }
  await dispatch?.(["shutdown"]);
  process.exit(0);
}

function watchNative(code) {
  const enter = () => {
    if (Atomics.compareExchange(code, 0, FREE, NATIVE) === ENDED) Atomics.wait(code, 0, ENDED);
  };
  const guard = (owner, name, trap) => {
    owner[name] = new Proxy(owner[name], { [trap](...args) { enter(); return Reflect[trap](...args); } });
  };
  guard(process, "dlopen", "apply");
  guard(globalThis, "Worker", "construct");
  guard(process.getBuiltinModule("node:worker_threads"), "Worker", "construct");
}

async function serveThread() {
  const { data } = await new Promise(resolve => addEventListener("message", resolve, { once: true }));
  const { port, flag, code, id, requests } = data;
  watchNative(code);
  const reply = (message, transfer = []) => {
    port.postMessage(message, transfer);
    Atomics.store(flag, 0, 1);
    Atomics.notify(flag, 0);
  };
  const waits = waits => reply({ waits });
  watch.hear = heard => { watch.waits = heard ? waits : null; };
  process.on("exit", code => reply({ error: "The thread of the node ended with code " + code, fatal: true }));
  globalThis[Symbol.for("gemma.connect")] = url => {
    const { port1, port2 } = new MessageChannel();
    reply({ connect: String(url), port: port2 }, [port2]);
    return port1;
  };
  if (process.platform === "linux") try {
    Atomics.store(id, 0, Number(readlinkSync("/proc/thread-self").split("/").at(-1)));
    setPriority(10);
  } catch {}
  try {
    for (const request of requests) await handle(request);
    dispatch(["serve", port, reply]);
  } catch (error) {
    port.onmessage = () => reply({ error: explain(error), fatal: true });
  }
}

(Bun.isMainThread ? serve : serveThread)();
