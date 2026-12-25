import { outside } from "./outside.js";
import { AsyncLocalStorage, Atoms, Buffer, channel, deserialize, makeProcess, path, placed, serialize, sources, stirred } from "./shims.js";
import { compiled } from "./script.js";
import { brief, tracer } from "./trace.js";

const realm = globalThis, encoder = new TextEncoder(), decoder = new TextDecoder(), ENGINE = "gemma/";
const wall = performance.now.bind(performance);

Error.stackTraceLimit = 40;

export function host({ get, width, memory, webgpu = () => { throw new Error("This browser has no WebGPU"); } }) {
  const traces = tracer();
  const packs = new Map(), codes = new Map(), own = new Map();

  function pack(name) {
    if (!packs.has(name)) packs.set(name, JSON.parse(get(name + ".json")));
    return packs.get(name);
  }

  const engine = pack("engine"), libraries = engine.libraries;

  function text(file) {
    if (own.has(file)) return own.get(file);
    if (!file.startsWith(ENGINE)) return null;
    const inner = file.slice(ENGINE.length), [, library] = /^libraries\/([^/]+)\//.exec(inner) ?? [];
    return library && library !== "core" ? pack("library-" + library)[inner] : engine.files[inner];
  }

  function located(name, from) {
    if (name === "@gemma/core") return ENGINE + "libraries/core/index.js";
    const [, library, inner] = /^@gemma\/([^/#]+)(?:\/(.+))?$/.exec(name) ?? [];
    if (library) {
      const open = libraries[library]?.exports[inner ? "./" + inner : "."];
      return ENGINE + "libraries/" + library + "/" + (open ?? inner ?? "index.js").replace(/^\.\//, "");
    }
    if (name.startsWith(".")) return path.normalize(path.join(path.dirname(from), name));
    return null;
  }

  const asset = url => url.includes(ENGINE) ? get(url.replace(/^.*gemma\/libraries\//, "libraries/"), "arraybuffer") : /^\/?assets\/[^?#]+$/.test(path.normalize(url)) ? get("../docs/" + path.normalize(url).replace(/^\//, ""), "arraybuffer") : null;
  const builtin = sources({ asset, webgpu, memory });
  const process = makeProcess(builtin);

  class World {
    constructor(outer = Object.create(realm)) {
      this.outer = outer;
      this.modules = new Map();
      this.words = [];
      this.cores = new Map();
      this.waits = new Map();
      this.around = outside(asset);
    }

    core(file) {
      const core = this.modules.get(ENGINE + "libraries/core/index.js");
      if (!this.cores.has(file)) this.cores.set(file, Object.create(core, Object.fromEntries(["ui", "gp", "instruments"].map(name => [name, { value: traces.watched(core[name], file), enumerable: true }]))));
      return this.cores.get(file);
    }

    run(file, code) {
      if (codes.get(file)?.code !== code) codes.set(file, { code, made: compiled(code), late: new Map() });
      const known = codes.get(file), exports = Object.create(null), share = (name, get) => Object.defineProperty(exports, name, { enumerable: true, configurable: true, get });
      const require = name => this.require(name, file), waits = [];
      this.modules.set(file, exports);
      this.waits.set(file, waits);
      try {
        let { made } = known;
        const late = made.needs.filter(name => { require(name); return this.waits.has(located(name, file)); }), key = late.join();
        if (late.length) made = known.late.get(key) ?? known.late.set(key, compiled(code, new Set(late))).get(key);
        const names = ["globalThis", "$exports", "$require", "$load", "$meta", "$share", "$pass", "$late", "Bun", "process", "Buffer", "Atomics", "self"];
        const start = (0, eval)(`(function (${this.words.join(", ")}) {"use strict"; return function (${names.join(", ")}) { ${made.code}\n}})\n//# sourceURL=${file.startsWith(ENGINE) ? file : "./" + file}`);
        start(...this.words.map(word => this.outer[word]))(this.outer, exports, require, async name => require(name), { url: "file:///" + file, main: false }, share,
          from => { for (const name in from) if (name !== "default") share(name, () => from[name]); }, (name, set) => {
            const from = located(name, file);
            set(this.modules.get(from));
            this.waits.get(from)?.push(() => set(this.modules.get(from)));
          }, this.around.Bun, process, Buffer, Atoms, this.self);
      } catch (error) {
        this.modules.delete(file);
        throw error;
      } finally { this.waits.delete(file); }
      for (const set of waits) set();
      return exports;
    }

    require(name, from) {
      const file = located(name, from);
      if (!file) return builtin(name);
      if (name === "@gemma/core" && own.has(from) && this.modules.has(file)) return this.core(from);
      if (this.modules.has(file)) return this.modules.get(file);
      const code = text(file);
      if (typeof code !== "string") throw new Error(`Cannot find module '${name}' from '${from}'`);
      return this.run(file, code);
    }

    prelude(source, api) {
      const names = source.slice(source.indexOf("{") + 1, source.indexOf("}")).match(/\w+/g);
      for (const name of names) this.outer[name] = api[name];
      this.words = names;
    }
  }

  const shared = new World(realm);
  const module = name => shared.require("./" + name + ".js", ENGINE + "src/nodes.js").default;
  const clocks = module("clock")(AsyncLocalStorage);
  const { Refused, Retold, explain, seconds } = shared.run(ENGINE + "src/telling.js", engine.telling);

  const stacked = error => {
    try {
      if (typeof error?.stack === "string") error.stack = `${error}\n` + error.stack.split("\n").map(line => /^(?: *at (?:(.*) \()?|(.*)@)?(\.\/[^@()]*:\d+:\d+)\)?$/.exec(line)).filter(Boolean).map(([, first, second, place, name = first ?? second]) => name ? `    at ${name} (${place})` : `    at ${place}`).join("\n");
    } catch {}
    return error;
  };
  const tell = (error, locate) => explain(stacked(error), locate);

  const homes = new Map();

  function seen(notes, kind, { execute, ...rest }) {
    const note = {}, slow = Object.prototype.toString.call(execute) === "[object AsyncFunction]", keep = value => { note.gave = value; return value; };
    notes.set(kind, note);
    const runs = function (context) {
      Object.assign(note, { times: (note.times ?? 0) + 1, got: { ...context.inputs } });
      const value = execute.call(this, context);
      return slow ? value.then(keep) : keep(value);
    };
    return { ...rest, execute: slow ? async function (context) { return runs.call(this, context); } : runs };
  }

  function reaching({ around, notes }, kind, { connect, execute }) {
    const note = data => { if (!execute) notes.set(kind, Object.assign(notes.get(kind) ?? {}, data)); };
    around.live = true;
    return async context => {
      const receive = await connect(Object.freeze({ ...context,
        emit(values) {
          const taken = context.emit(values);
          if (taken) note({ gave: values && { ...notes.get(kind)?.gave, ...values } });
          return taken;
        },
        watch(control, tell) {
          around.controls.add(control);
          const stop = context.watch(control, tell);
          return () => { around.controls.delete(control); stop(); };
        },
      }));
      return typeof receive !== "function" ? receive : given => {
        note({ got: { ...given.inputs } });
        return receive(given);
      };
    };
  }

  function noted({ notes, around }, kind, file, core, { execute, display, ...rest }) {
    const reads = {}, note = { reads };
    notes.set(kind, note);
    const slow = Object.prototype.toString.call(execute) === "[object AsyncFunction]", runs = typeof execute === "function" && function (context) {
      const { inputs, config } = context, { saveState, previous } = rest.remembers ? context : {}, drive = rest.drives && context.drive;
      Object.assign(note, { times: (note.times ?? 0) + 1, got: { ...inputs }, had: previous?.state, kept: previous?.state });
      const watched = Object.create(context, {
        inputs: { value: traces.read(inputs, file, reads), enumerable: true }, config: { value: traces.read(config, file, reads), enumerable: true },
        ...drive && { drive: { value: (control, value) => { drive(control, value); around.driven.set(control, brief(value)); }, enumerable: true } },
        ...saveState && { saveState: { value: state => { saveState(state); note.kept = state; }, enumerable: true } },
      });
      const keep = value => { note.gave = value; return value; };
      note.fell = undefined;
      try {
        const value = execute.call(this, watched);
        return slow ? value.then(keep, error => { note.fell = traces.lines(error, file); throw error; }) : keep(value);
      } catch (error) {
        note.fell = traces.lines(error, file);
        throw error;
      }
    }, own = { ...rest, ...execute !== undefined && { execute: slow ? async function (context) { return runs.call(this, context); } : runs || execute } };
    if (Array.isArray(display)) note.parts = traces.told(display);
    if (typeof display !== "function") return display === undefined ? own : { ...own, display };
    own.display = function (context) {
      traces.kept(core.gp);
      note.fell = undefined;
      if (!execute && !rest.connect) note.got = Object.fromEntries(Object.entries(context.ports ?? {}).map(([port, { value }]) => [port, value]));
      try {
        const list = display.call(this, Object.create(context, { config: { value: traces.read(context.config, file, reads), enumerable: true } }));
        if (Array.isArray(list)) note.parts = traces.told(list);
        return list;
      } catch (error) {
        note.fell = traces.lines(error, file);
        throw error;
      }
    };
    return own;
  }

  const helpers = new Map();
  function helped(url) {
    const file = decodeURIComponent(String(url)).replace(/^file:\/\/\//, "");
    if (!helpers.has(file)) {
      const world = new World(), [near, far] = channel();
      world.self = far;
      world.require("./" + path.basename(file), file);
      helpers.set(file, near);
    }
    const [near, far] = channel();
    helpers.get(file).postMessage({ port: far });
    return near;
  }

  let begun;
  function instance() {
    const world = new World(), { outer, around } = world, facts = new Map(), notes = new Map(), ports = [], threads = [];
    const load = name => world.require("./" + name + ".js", ENGINE + "src/nodes.js").default;
    const api = world.require("@gemma/core", "");
    outer[Symbol.for("gemma.core")] = api;
    outer[Symbol.for("gemma.connect")] = url => {
      ports.push(helped(url));
      return ports.at(-1);
    };
    function spawn(requests) {
      const thread = instance(), [port, own] = channel(), flag = new Int32Array(1);
      threads.push(thread);
      const said = message => {
        own.postMessage(message);
        Atoms.store(flag, 0, 1);
        Atoms.notify(flag, 0);
      };
      try {
        for (const request of [begun, ...requests]) thread.handle(request);
        thread.serve(own, said);
      } catch (error) {
        own.onmessage = () => said({ error: tell(error), fatal: true });
      }
      return {
        port, flag, native: () => false, starved: () => () => 0, take() {},
        stop() {
          port.close();
          thread.close();
          threads.splice(threads.indexOf(thread), 1);
        },
      };
    }
    let dispatch;
    const watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit: fn => fn(), starved: 0, awaited: null, starving: () => () => 0, beat() {}, again() {} };
    const probe = { on: false, nodes: new Map(), counted: 0, now: wall, add() {}, count() {} };
    const sheet = { put: block => block, take: placed, give() {} };
    const leaves = [];
    const sharing = {
      hidden: () => 0, open: () => 0, makeSheet: () => sheet,
      page: size => ({ file: { bytes: new Uint8Array(size) }, get path() { return leaves.push(this.file.bytes) - 1; } }),
      read: ({ file, at, size }) => file ? file.bytes.slice(at, at + size) : null,
      write: ({ file, at, size }, { buffer, byteOffset }) => file.bytes.set(new Uint8Array(buffer, byteOffset, size), at),
    };
    const run = fn => {
      try { return fn(); } finally {
        watch.node = null;
        clocks.leave();
      }
    };
    return {
      facts, notes, threads, around, leaves, windows: new Map(),
      serve: (port, said) => dispatch(["serve", port, said]),
      close() {
        for (const port of ports) port.close();
        for (const thread of threads) thread.close();
      },
      handle(request) {
        const [op, arg, , extra] = request;
        if (op === "init") {
          begun = request;
          world.prelude(arg.prelude, api);
          dispatch = load("nodes")({
            make: { ...Object.fromEntries(engine.parts.map(([name, file]) => [name, load(file)])), pictures: load("pictures")(2 ** 28) },
            core: api, lists: load("lists")(), toolkit: motion => world.run(ENGINE + "src/ui.js", engine.toolkit).default(motion), toolkitText: () => engine.plain,
            watch, serialize, deserialize, probe, clocks, sharing, sheet, explain: tell, graphics: file => world.require("@gemma/graphics/" + file, ENGINE + "src/nodes.js"), Retold, Refused, seconds, resolve: path => path,
            disk: { stamp: () => "", look: async () => "" }, defaultHz: arg.defaultHz, programs: around.programs, spawn,
          });
          run(() => dispatch(["installUi", null, true]));
          return "null";
        }
        if (op === "register") {
          dispatch(["clearDefinition"]);
          const file = homes.get(arg) ?? extra ?? arg + ".js";
          world.modules.delete(file);
          const module = world.run(file, request[2]), { default: node } = module;
          const reaches = typeof node?.connect === "function" ? { ...node, connect: reaching({ notes, around }, arg, node) } : node, calls = typeof node?.execute === "function";
          const watched = arg === "given" || !node || typeof node !== "object" ? module : { default: own.has(file) ? noted({ notes, around }, arg, file, api, reaches) : calls ? seen(notes, arg, reaches) : reaches };
          const known = run(() => dispatch(request, watched));
          facts.set(arg, JSON.parse(known));
          return known;
        }
        return run(() => dispatch(request));
      },
    };
  }

  let wasm, parts = [];
  const instances = [];
  const bytes = (at, size) => new Uint8Array(wasm.memory.buffer, at, size);
  const imports = {
    page: {
      open: () => instances.push(instance()) - 1,
      close(engine) {
        instances[engine].close();
        instances[engine] = null;
      },
      exchange(engine, at, size, places, count) {
        const request = JSON.parse(decoder.decode(bytes(at, size)));
        const spots = new Uint32Array(wasm.memory.buffer.slice(places, places + 8 * count));
        const blocks = Array.from({ length: count }, (_, i) => bytes(spots[2 * i], spots[2 * i + 1]).slice());
        if (count) request.push(blocks);
        try {
          const result = instances[engine].handle(request);
          if (ArrayBuffer.isView(result)) {
            parts = [new Uint8Array(result.buffer, result.byteOffset, result.byteLength)];
            return (result instanceof Float32Array ? "f" : "b").charCodeAt(0);
          }
          parts = [encoder.encode((result?.json ?? result ?? "null").toWellFormed()), ...(result?.blocks ?? []).map(block => block.file ? block.file.bytes : new Uint8Array(block.buffer, block.byteOffset, block.byteLength))];
          return "j".charCodeAt(0);
        } catch (error) {
          parts = [encoder.encode(JSON.stringify(tell(error)).toWellFormed())];
          return "e".charCodeAt(0);
        }
      },
      parts: () => parts.length,
      size: part => parts[part].length,
      take: (part, to) => bytes(to, parts[part].length).set(parts[part]),
      width: (at, size, title) => width(decoder.decode(bytes(at, size)), !!title),
    },
  };

  function ask(...request) {
    const line = encoder.encode(JSON.stringify(request)), at = wasm.room(line.length);
    bytes(at, line.length).set(line);
    const answer = wasm.ask(at, line.length), [good, value] = JSON.parse(decoder.decode(bytes(answer, wasm.answered())));
    if (!good) throw new Error(value);
    return value;
  }

  function source(kind) {
    const [, library, node] = /^@gemma\/([^#]+)#(.+)$/.exec(kind) ?? [];
    if (!library) {
      const [, pack, name] = /^([^#]+)#(.+)$/.exec(kind) ?? [];
      if (!pack) return own.get(kind + ".js");
      const place = JSON.parse(own.get(`libraries/${pack}/package.json`) ?? "{}").gemma?.nodes[name];
      if (!place) return undefined;
      homes.set(kind, path.join("libraries", pack, place));
      return own.get(homes.get(kind));
    }
    const file = ENGINE + path.join("libraries", library, libraries[library].nodes[node]);
    homes.set(kind, file);
    return text(file);
  }

  function framed(stage, ids, whole) {
    const frame = ask("frame", stage, ids, null, whole);
    frame.prints = Object.fromEntries(frame.prints.map(print => {
      const at = wasm.print(stage, print);
      return [print, bytes(at, wasm.answered()).slice()];
    }));
    return frame;
  }

  const homesOf = new Map(), layouts = new Map(), told = new Map(), panelViews = new Map();

  function laid(stage, ids, titles, sizes) {
    const fresh = {};
    for (const id of ids) {
      const layout = ask("card", stage, id, titles[id] ?? id, sizes?.[id] ?? null), key = stage + ":" + id, text = JSON.stringify(layout);
      if (layouts.get(key) !== text) {
        layouts.set(key, text);
        fresh[id] = layout;
      }
    }
    return fresh;
  }

  function boarded(stage, titles) {
    const panelView = ask("pieces", stage, titles), text = JSON.stringify(panelView), key = stage + ":";
    if (!panelView || panelViews.get(key) === text) return undefined;
    panelViews.set(key, text);
    return panelView;
  }

  function windowed({ windows }) {
    const fresh = {};
    for (const [id, { bytes, width, height }] of windows) {
      const head = new Int32Array(bytes.buffer, 0, 2), slot = head[1] & 3, wide = 64 * Math.ceil(width / 64), size = 4 * wide * height;
      if (head[0] === head[1]) continue;
      [, head[0]] = head;
      fresh[id] = slot === 3 ? null : { width, height, wide, bytes: bytes.slice(64 + slot * size, 64 + (slot + 1) * size) };
    }
    return fresh;
  }

  function noticed(stage) {
    const fresh = {};
    const homes = homesOf.get(stage).flatMap(home => [home, ...home.threads]);
    for (const kind of homes[0].notes.keys()) {
      const all = homes.map(({ notes }) => notes.get(kind)).filter(Boolean), { got, had, kept, gave, times } = all.reduce((most, note) => (note.times ?? 0) > (most.times ?? 0) || !most.got ? note : most), reads = {}, parts = Object.assign({}, ...all.map(({ parts }) => parts));
      for (const { reads: some } of all) for (const key in some) reads[key] = [...new Set([...reads[key] ?? [], ...some[key]])];
      const values = part => part && typeof part === "object" && !Array.isArray(part) && !part.texture ? Object.fromEntries(Object.entries(part).map(([key, value]) => [key, brief(value)])) : part == null ? {} : { "": brief(part) };
      const note = { times, got: values(got), kept: kept === undefined ? "" : brief(kept), had: had === undefined ? "" : brief(had), gave: gave === null ? null : values(gave), reads, parts, fell: all.flatMap(({ fell }) => fell ?? []) }, key = stage + ":" + kind, text = JSON.stringify(note);
      if (told.get(key) !== text) {
        told.set(key, text);
        fresh[kind] = JSON.parse(text);
      }
    }
    return fresh;
  }

  const calls = {
    open(kinds, files, graph) {
      for (const [file, code] of Object.entries(files)) own.set(file, code);
      const { stage, wrong } = ask("open", engine.prelude, kinds.map(kind => [kind, source(kind) ?? ""])), home = instances.at(-1);
      homesOf.set(stage, [home]);
      if (Object.keys(wrong).length) return { stage, faults: wrong };
      return { stage, faults: wrong, facts: Object.fromEntries(home.facts), ...ask("graph", stage, graph) };
    },
    async play(stage, time, ids, titles, { limit = 8, whole = false, sizes, patience = 2000 } = {}) {
      if (whole) for (const known of [layouts, told, panelViews]) for (const key of known.keys()) if (key.startsWith(stage + ":")) known.delete(key);
      const known = instances.length, until = wall() + patience;
      let went = ask("advance", stage, time, limit), frame = framed(stage, ids, whole);
      for (let rest = 0; frame.late && wall() < until; rest = 50) {
        await stirred(rest);
        went = { ...ask("advance", stage, time, limit), steps: went.steps };
        const more = framed(stage, ids, false);
        frame = { ...more, ...Object.fromEntries(["displays", "parts", "prints"].map(part => [part, { ...frame[part], ...more[part] }])) };
      }
      homesOf.get(stage).push(...instances.slice(known));
      return { went, ...frame, notes: noticed(stage), outside: homesOf.get(stage)[0].around.told(), layouts: laid(stage, Object.keys(frame.displays), titles, sizes), panelView: boarded(stage, titles), windows: windowed(homesOf.get(stage)[0]) };
    },
    async knock(stage, page) { return homesOf.get(stage)[0].around.pages.get(page)?.(); },
    turn(stage, control, value) { homesOf.get(stage)[0].handle(["touch", [[control, value, null]]]); },
    async check(stage, id, key, text) {
      for (const until = wall() + 4000; wall() < until; await stirred(50)) {
        const answer = JSON.parse(homesOf.get(stage)[0].handle(["check", id, key, text]));
        if (answer !== "late") return answer;
      }
      return true;
    },
    windows(stage, told, sizes) {
      const [{ windows, leaves, handle }] = homesOf.get(stage);
      ask("windows", stage, told);
      for (const id of windows.keys()) if (!sizes[id]) windows.delete(id);
      for (const [id, leaf] of Object.entries(JSON.parse(handle(["windows", sizes])))) {
        windows.set(id, { bytes: leaves[leaf], ...sizes[id] });
        delete leaves[leaf];
      }
    },
    close(stage) {
      homesOf.delete(stage);
      return ask("close", stage);
    },
    source,
    cap: () => JSON.parse(instances.find(Boolean).handle(["portCap"])),
  };
  for (const name of ["graph", "look", "advance", "act", "values", "reset", "fit", "word", "card", "lead", "panel", "fittings", "terminals"]) calls[name] = (...given) => ask(name, ...given);
  return { calls, endless: engine.endless, start: async code => { wasm = (await WebAssembly.instantiate(code, imports)).instance.exports; } };
}
