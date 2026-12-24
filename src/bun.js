import { dlopen } from "bun:ffi";
import { deserialize, serialize } from "bun:jsc";
import { AsyncLocalStorage } from "node:async_hooks";
import { Console } from "node:console";
import { constants, existsSync, openSync, readFileSync, statSync, writeSync } from "node:fs";
import { stat } from "node:fs/promises";
import { setPriority, totalmem } from "node:os";
import { dirname, extname, isAbsolute, join, resolve, sep } from "node:path";
import { Script } from "node:vm";
import { receiveMessageOnPort } from "node:worker_threads";

const wall = performance.now.bind(performance);
const write = responses();
process.stdout.write = process.stderr.write.bind(process.stderr);
globalThis.console = new Console(process.stderr);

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
  return process.stdout.write.bind(process.stdout);
}

let entry, fallbackCore, overlay;
function moduleSource(path, source) {
  const ext = extname(path).slice(1);
  const loader = ["jsx", "tsx"].includes(ext) ? ext : ext.endsWith("ts") ? "ts" : "js";
  return { contents: source, loader };
}
let sequence = 0;

const LIBRARY = /^(?:@gemma|(?:\.\.\/)+libraries)\/(?!core$)([^/]+)(\/.+)?$/;
let libraries, apart = false, resolving = false;
function builtIn(path) {
  const [, name, file] = path.match(LIBRARY);
  const dir = join(libraries, name);
  const { exports } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const key = file ? "." + file : ".";
  const target = typeof exports === "string" ? { ".": exports }[key] : exports?.[key];
  return Bun.resolveSync(typeof target === "string" ? target : file ? key : "./index.js", dir);
}

Bun.plugin({
  name: "gemma",
  setup(build) {
    build.onResolve({ filter: /^@gemma\/core$/ }, () => {
      if (fallbackCore) return { path: "core", namespace: "gemma" };
    });
    build.onResolve({ filter: LIBRARY }, ({ path, importer }) => {
      if (!libraries || resolving) return;
      const from = importer.startsWith("gemma:") ? importer.slice(6) : importer;
      const dir = isAbsolute(from) && !from.startsWith("///node-") ? dirname(from) : process.cwd();
      const ways = [() => Bun.resolveSync(path, dir), () => builtIn(path)];
      const [first, second] = apart ? ways.reverse() : ways;
      resolving = true;
      try { return { path: first() }; }
      catch (error) {
        try { return { path: second() }; }
        catch { throw error; }
      } finally { resolving = false; }
    });
    build.onLoad({ filter: /.*/, namespace: "gemma" }, ({ path }) => {
      if (path === "core") return { contents: fallbackCore, loader: "js" };
      if (path !== entry?.path) throw Error("Unknown Gemma module " + path);
      return entry.module;
    });
    build.onLoad({ filter: /\?gemma=\d+$/ }, ({ path }) => {
      if (path === entry?.path) return entry.module;
    });
    build.onLoad({ filter: /\.[cm]?[jt]sx?$/ }, ({ path }) => {
      if (path === overlay?.path) return overlay.module;
    });
    build.onResolve({ filter: /.*/ }, ({ path, importer, namespace }) => {
      if (namespace !== "gemma") return;
      const dir = importer.startsWith("gemma:///node-") ? process.cwd() : dirname(importer.slice(6));
      return { path: Bun.resolveSync(path, dir) };
    });
  },
});

async function load(source, origin) {
  const suffix = ++sequence;
  const path = origin ? resolve(origin) + "?gemma=" + suffix : "///node-" + suffix + ".js";
  entry = { path, module: moduleSource(origin ?? path, source) };
  try {
    return await import(origin && existsSync(origin) ? path : "gemma:" + path);
  } finally {
    entry = null;
  }
}

let dispatch, clocks, compiled, budget, callback, setup, thread;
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
const stampOf = about => about ? [about.mtimeMs, about.size, about.ino].join() : "";
const disk = {
  stamp(path) {
    try { return stampOf(statSync(path)); } catch { return ""; }
  },
  look: path => stat(path).then(stampOf, () => ""),
};
const watch = { node: null, budget: 0, limited: false, limit, beat: heartbeat() };
const invoke = new Script("globalThis[Symbol.for('gemma.invoke')]()", { filename: "invoke.js" });
Object.defineProperty(globalThis, Symbol.for("gemma.invoke"), { value: () => callback() });

function limit(fn, timeout = budget) {
  if (!timeout) return fn();
  callback = fn;
  try { return invoke.runInThisContext({ timeout }); }
  finally { callback = null; }
}

function heartbeat() {
  const path = process.argv.at(-1);
  if (!Bun.isMainThread || !path?.endsWith(".beat")) return () => {};
  try {
    const cells = new Uint32Array(Bun.mmap(path, { shared: true }).buffer, 0, 2);
    return node => { cells[1] = node; cells[0]++; };
  } catch {
    const cells = new Uint32Array(2), file = openSync(path, "r+");
    return node => {
      cells[1] = node;
      cells[0]++;
      writeSync(file, cells, 0, 8, 0);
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
    watch.beat(0);
    clocks.leave();
  }
}

const helpers = new Map();
function connect({ connect: url, port }) {
  let worker = helpers.get(url);
  if (!worker) {
    helpers.set(url, worker = new Worker(url));
    worker.addEventListener("close", () => helpers.delete(url));
    worker.unref();
  }
  worker.postMessage({ port }, [port]);
}

const FREE = 0, NATIVE = 1, ENDED = 2;
function spawn(requests, closed) {
  thread ??= URL.createObjectURL(new Blob([setup[1].scripts.bun], { type: "text/javascript" }));
  const worker = new Worker(thread);
  const { port1: port, port2 } = new MessageChannel();
  const flag = new Int32Array(new SharedArrayBuffer(4));
  const code = new Int32Array(new SharedArrayBuffer(4));
  worker.addEventListener("close", closed);
  worker.postMessage({ port: port2, flag, code, requests: [setup, ...requests] }, [port2]);
  return {
    port, flag, connect,
    native: () => Atomics.load(code, 0) === NATIVE,
    take() {
      for (let next; (next = receiveMessageOnPort(port));) {
        if (!next.message.connect) return next.message;
        connect(next.message);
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
      ({ libraries, apart } = arg);
      if (arg.overlay) {
        const [file, source] = arg.overlay;
        overlay = { path: resolve(file), module: moduleSource(file, source) };
      }
      const script = name => new Script(arg.scripts[name], { filename: name + ".js" }).runInThisContext();
      clocks = script("clock")(AsyncLocalStorage);
      for (const name of ["time", "timeLog", "timeEnd"]) {
        const measure = console[name];
        console[name] = (...args) => clocks.outside(() => measure.apply(console, args));
      }
      let core;
      try { core = !apart && Bun.resolveSync("@gemma/core", process.cwd()); } catch {}
      if (!core) {
        fallbackCore = arg.scripts.core;
        core = "gemma:core";
      }
      const api = await import(core);
      Object.defineProperty(globalThis, Symbol.for("gemma.core"), { value: api });
      new Script(arg.prelude, { filename: "prelude.js" }).runInThisContext(budget ? { timeout: budget } : {});
      const parts = ["simulation", "io", "background", "items", "sound", "helper", "film", "live", "lists"].map(name => [name, script(name)]);
      dispatch = script("nodes")({
        ...Object.fromEntries(parts), pictures: script("pictures")(totalmem() / 4),
        watch, api, serialize, deserialize, probe, clocks, explain, Retold, Refused, seconds, resolve, disk, defaultHz: arg.defaultHz, programs: arg.programs, spawn: Bun.isMainThread && spawn,
      });
      run(() => dispatch(["installUi", arg.ui, !!budget]));
      if (overlay) {
        if (existsSync(overlay.path)) await import(overlay.path);
        else await load(overlay.module.contents, overlay.path);
      }
      return;
    }
    case "move":
      moves.push([arg, value]);
      process.chdir(moved(process.cwd(), arg, value));
      return dispatch([op, path => moved(path, arg, value)]);
    case "installUi":
      run(() => dispatch(request));
      setup[1].ui = arg;
      return;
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
  const own = ["advance", "play", "refresh", "draw", "buffer", "picture", "paintSnapshot", "paintAhead"].includes(op);
  return run(() => dispatch(request), own);
}

class Retold extends Error {
  constructor(text) {
    super(text);
    this.text = text;
  }
}

class Refused extends TypeError {}

const moves = [];
const moved = (path, from, to) => path === from || path.startsWith(from) && /[\\/]/.test(path[from.length]) ? to + path.slice(from.length) : path;

const clean = text => moves.reduce((text, [from, to]) => text.replaceAll(from + sep, to + sep), text).replace(/gemma:(?:\/\/)?(?=\/|[A-Z]:)/g, "").replace(/\?gemma=\d+/g, "");

const seconds = ms => Number((ms / 1000).toPrecision(2)) + " s";

function explain(error, locate = stack => stack) {
  if (error instanceof Retold) return error.text;
  if (error?.code === "ERR_SCRIPT_EXECUTION_TIMEOUT") return `The code took longer than ${seconds(budget)} and was stopped.`;
  try {
    const [first] = error?.errors ?? [], place = (first ?? error)?.position;
    if (place) return clean((first ?? error).message + `\n    at ${place.file}:${place.line}:${place.column}`);
    const { message, name, stack } = Object(error);
    const text = typeof error === "string" ? error : typeof message === "string" ? message || name : "The code threw " + error;
    const lines = typeof stack === "string" ? locate(stack).split("\n").filter(line => line.startsWith("    at ")) : [];
    const own = lines.filter(line => /[\\/]/.test(line) && !line.includes("[eval]"));
    return clean([text || "Error", ...own.length || error instanceof Refused ? own : lines].join("\n"));
  } catch {
    return "The code threw something that cannot be read";
  }
}

async function* requests() {
  const parts = [], blocks = [];
  let block, filled = 0;
  for await (let chunk of Bun.stdin.stream()) {
    while (chunk.length) {
      if (block) {
        const part = chunk.subarray(0, block.length - filled);
        block.set(part, filled);
        filled += part.length;
        chunk = chunk.subarray(part.length);
        if (filled === block.length) block = null;
        continue;
      }
      const end = chunk.indexOf(10);
      parts.push(end < 0 ? chunk : chunk.subarray(0, end));
      if (end < 0) break;
      chunk = chunk.subarray(end + 1);
      const line = Buffer.concat(parts.splice(0)).toString();
      if (line[0] !== "m") yield [line, blocks.splice(0)];
      else {
        const bytes = new Uint8Array(Number(line.slice(1)));
        blocks.push(bytes);
        if (bytes.length) [block, filled] = [bytes, 0];
      }
    }
  }
}

const readable = json => !json.includes("\\ud") ? json
  : json.replace(/\\\\|\\ud[89a-f][0-9a-f]{2}/g, found => found === "\\\\" ? found : "\\ufffd");

function send(kind, { buffer, byteOffset, byteLength }) {
  write(kind + byteLength + "\n");
  write(Buffer.from(buffer, byteOffset, byteLength));
}

async function serve() {
  for await (const [line, blocks] of requests()) {
    const start = wall();
    let operation = "?";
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
  const { port, flag, code, requests } = data;
  watchNative(code);
  const reply = (message, transfer = []) => {
    port.postMessage(message, transfer);
    Atomics.store(flag, 0, 1);
    Atomics.notify(flag, 0);
  };
  process.on("exit", code => reply({ error: "The thread of the node ended with code " + code, fatal: true }));
  globalThis[Symbol.for("gemma.connect")] = url => {
    const { port1, port2 } = new MessageChannel();
    reply({ connect: String(url), port: port2 }, [port2]);
    return port1;
  };
  if (process.platform === "linux") try { setPriority(10); } catch {}
  try {
    for (const request of requests) await handle(request);
    dispatch(["serve", port, reply]);
  } catch (error) {
    port.onmessage = () => reply({ error: explain(error), fatal: true });
  }
}

await (Bun.isMainThread ? serve() : serveThread());
