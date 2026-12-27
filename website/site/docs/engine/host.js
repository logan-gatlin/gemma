import { outside } from "./outside.js";
import { AsyncLocalStorage, Atoms, Buffer, channel, makeProcess, path, realmOf, scopeOf, sources, stirred } from "../../../../page/shims.js";
import { stand } from "../../../../page/stand.js";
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

  const main = ENGINE + "libraries/core/index.ts";

  function located(name, from) {
    if (name === "@gemma/core") return main;
    const [, library, inner] = /^@gemma\/([^/#]+)(?:\/(.+))?$/.exec(name) ?? [];
    if (library) {
      const open = libraries[library]?.exports[inner ? "./" + inner : "."];
      return ENGINE + "libraries/" + library + "/" + (open ?? inner ?? "index.ts").replace(/^\.\//, "");
    }
    if (name.startsWith(".")) return path.normalize(path.join(path.dirname(from), name));
    return null;
  }

  const asset = url => url.includes(ENGINE) ? get(url.replace(/^.*gemma\/libraries\//, "libraries/"), "arraybuffer") : /^\/?assets\/[^?#]+$/.test(path.normalize(url)) ? get("../docs/" + path.normalize(url).replace(/^\//, ""), "arraybuffer") : null;
  const builtin = sources({ asset, webgpu, memory });
  const process = makeProcess(builtin);

  class World {
    constructor(outer = realmOf()) {
      this.outer = outer;
      this.modules = new Map();
      this.words = ["Date", "performance"];
      this.cores = new Map();
      this.waits = new Map();
      this.around = outside(asset);
    }

    core(file) {
      const core = this.modules.get(main);
      if (!this.cores.has(file)) this.cores.set(file, Object.create(core, { gp: { value: traces.watched(core.gp, file), enumerable: true } }));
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
      if (!this.modules.has(file)) {
        const code = text(file);
        if (typeof code !== "string") throw new Error(`Cannot find module '${name}' from '${from}'`);
        this.run(file, code);
      }
      const module = this.modules.get(file);
      return name === "@gemma/ui" && own.has(from) ? traces.watched(module, from) : module;
    }

    prelude(source, api) {
      const names = source.slice(source.indexOf("{") + 1, source.indexOf("}")).match(/\w+/g);
      for (const name of names) this.outer[name] = api[name];
      this.words.push(...names);
    }
  }

  const shared = new World(realm);
  const module = name => shared.require("./" + name + ".ts", ENGINE + "src/nodes.ts").default;
  const telling = module("telling")({ budget: () => 2000, here: () => ENGINE });

  const stacked = error => {
    try {
      if (typeof error?.stack === "string") error.stack = `${error}\n` + error.stack.split("\n").map(line => /^(?: *at (?:(.*) \()?|(.*)@)?(\.\/[^@()]*:\d+:\d+)\)?$/.exec(line)).filter(Boolean).map(([, first, second, place, name = first ?? second]) => name ? `    at ${name} (${place})` : `    at ${place}`).join("\n");
    } catch {}
    return error;
  };
  const tell = (error, locate) => telling.explain(stacked(error), locate);

  const homes = new Map();

  function observed(make, notes) {
    return { ...make, cards(api) {
      return make.cards({ ...api, seen(step, ...args) {
        const sample = api.seen(step, ...args), note = notes.get(step?.kind);
        if (note && sample?.inputs) {
          const memory = step.spread.length ? sample.memory : sample.previous?.state;
          note.got = api.bundler(step.def.names)(api.lists.bare(sample.inputs));
          note.gave = api.lists.bare({ ...memory, ...sample.value });
        }
        return sample;
      } });
    } };
  }

  function noted(note, file, core, node) {
    const { execute, display } = node, { reads } = note, own = { ...node };
    const read = given => traces.read(given, file, reads);
    const fail = error => {
      note.fell = traces.lines(error, file);
      throw error;
    };
    if (typeof execute === "function") own.execute = new Proxy(execute, { apply(fn, self, [given, last]) {
      note.fell = undefined;
      try {
        const answer = fn.call(self, read(given), last);
        if (answer instanceof Promise) return answer.catch(fail);
        if (Object.prototype.toString.call(fn) === "[object AsyncGeneratorFunction]") {
          const next = answer.next.bind(answer);
          answer.next = value => next(read(value)).catch(fail);
        }
        return answer;
      } catch (error) { fail(error); }
    } });
    if (typeof display !== "function") return own;
    own.display = function (given, current) {
      traces.kept(core.gp);
      note.fell = undefined;
      try {
        return traces.displayed(note, display.call(this, read(given), current));
      } catch (error) { fail(error); }
    };
    return own;
  }

  const helpers = new Map();
  function helped(url) {
    const file = decodeURIComponent(String(url)).replace(/^file:\/\/\//, "");
    if (!helpers.has(file)) {
      const [near, far] = channel(), world = new World(scopeOf(far));
      world.self = world.outer;
      world.require("./" + path.basename(file), file);
      helpers.set(file, near);
    }
    const [near, far] = channel();
    helpers.get(file).postMessage({ port: far });
    return near;
  }

  let begun;
  function instance() {
    const world = new World(), { outer, around } = world, facts = new Map(), notes = new Map(), ports = [];
    const load = name => {
      const make = world.require("./" + name + ".ts", ENGINE + "src/nodes.ts").default;
      return name === "factories" ? budget => observed(make(budget), notes) : make;
    };
    outer.Date = class extends Date {};
    outer.performance = { now: wall, timeOrigin: performance.timeOrigin };
    const clocks = load("clock")(AsyncLocalStorage);
    const api = world.require("@gemma/core", "");
    outer[Symbol.for("gemma.core")] = api;
    outer[Symbol.for("gemma.connect")] = url => {
      ports.push(helped(url));
      return ports.at(-1);
    };
    let bench;
    return {
      facts, notes, around, windows: new Map(),
      get threads() { return bench.threads; },
      get leaves() { return bench.leaves; },
      ask: request => bench.ask(request),
      close() {
        for (const port of ports) port.close();
        bench?.close();
      },
      handle(request) {
        const [op, arg, , extra] = request;
        if (op === "init") {
          begun = request;
          world.prelude(arg.prelude, api);
          bench = stand({
            load, core: api, clocks, telling: { ...telling, explain: tell }, wall, inputs: around.inputs, programs: around.programs, office: around.office, defaultHz: arg.defaultHz,
            toolkit: motion => traces.toolkit(world.run(ENGINE + "src/ui.ts", engine.toolkit).default(motion)), toolkitText: () => engine.plain,
            graphics: file => world.require("@gemma/graphics/" + file, ENGINE + "src/nodes.ts"),
            another(requests) {
              const thread = instance();
              for (const request of [begun, ...requests]) thread.handle(request);
              return thread;
            },
          });
          return "null";
        }
        if (op === "register") {
          bench.ask(["clearDefinition"]);
          const file = homes.get(arg) ?? extra ?? arg + ".js";
          world.modules.delete(file);
          const module = world.run(file, request[2]), { default: node } = module;
          const note = { reads: {} };
          if (arg !== "given") notes.set(arg, note);
          const watched = arg !== "given" && own.has(file) && node && typeof node === "object";
          const known = bench.ask(request, watched ? { default: noted(note, file, api, node) } : module);
          facts.set(arg, JSON.parse(known));
          return known;
        }
        const result = bench.ask(request);
        if (op === "advance" || op === "play") around.hear(JSON.parse(result));
        return result;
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
      width: (at, long, ...look) => width(decoder.decode(bytes(at, long)), ...look),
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
    const known = instances.length, frame = ask("frame", stage, ids, whole);
    homesOf.get(stage).push(...instances.slice(known));
    frame.prints = Object.fromEntries(frame.prints.map(print => {
      const at = wasm.print(stage, print);
      return [print, bytes(at, wasm.answered()).slice()];
    }));
    return frame;
  }

  const homesOf = new Map(), layouts = new Map(), told = new Map(), panelViews = new Map();

  function laid(stage, ids, titles) {
    const fresh = {};
    for (const id of ids) {
      const layout = ask("card", stage, id, titles[id] ?? id), key = stage + ":" + id, text = JSON.stringify(layout);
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
    for (const [kind, { got, gave }] of homes[0].notes) {
      const all = homes.map(({ notes }) => notes.get(kind)).filter(Boolean), reads = {}, parts = Object.assign({}, ...all.map(({ parts }) => parts));
      for (const { reads: some } of all) for (const key in some) reads[key] = [...new Set([...reads[key] ?? [], ...some[key]])];
      const values = (part = {}) => Object.fromEntries(Object.entries(part).map(([key, value]) => [key, brief(value)]));
      const note = { got: values(got), gave: gave && Object.values(gave).every(value => value === null) ? null : values(gave), reads, parts, fell: all.flatMap(({ fell }) => fell ?? []) }, key = stage + ":" + kind, text = JSON.stringify(note);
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
    async play(stage, time, ids, titles, { limit = 8, mode = "advance", whole = false, patience = 2000 } = {}) {
      if (whole) for (const known of [layouts, told, panelViews]) for (const key of known.keys()) if (key.startsWith(stage + ":")) known.delete(key);
      const [home] = homesOf.get(stage), until = wall() + patience;
      let went = ask(mode, stage, time, limit);
      while (went.pending && wall() < until) {
        await home.ask(["settle", mode === "advance" ? until - wall() : 1]);
        went = ask("advance", stage, went.time, 1);
        if (mode !== "advance") break;
      }
      let frame = framed(stage, ids, whole);
      function refresh() {
        const more = framed(stage, ids, false);
        frame = { ...more, ...Object.fromEntries(["displays", "parts", "prints"].map(part => [part, { ...frame[part], ...more[part] }])) };
      }
      for (let rest = 0; frame.late && !went.pending && wall() < until; rest = 50) {
        await stirred(rest);
        went = { ...ask(mode === "step" ? "live" : mode, stage, mode === "step" ? went.time : time, limit), steps: went.steps };
        refresh();
      }
      const cards = laid(stage, Object.keys(frame.displays), titles);
      if (Object.keys(frame.displays).length && ask("settle", stage)) {
        refresh();
        Object.assign(cards, laid(stage, Object.keys(frame.displays), titles));
      }
      return { went, ...frame, notes: noticed(stage), outside: home.around.told(), layouts: cards, panelView: boarded(stage, titles), windows: windowed(home) };
    },
    async knock(stage, page) { return homesOf.get(stage)[0].around.pages.get(page)?.(); },
    turn(stage, control, value) {
      const [home] = homesOf.get(stage);
      home.around.inputs.set(control, value);
      home.handle(["touch", [[control, value]]]);
    },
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
  for (const name of ["graph", "advance", "act", "values", "reset", "fit", "word", "card", "lead", "panel", "fittings", "terminals"]) calls[name] = (...given) => ask(name, ...given);
  return { calls, endless: engine.endless, start: async code => { wasm = (await WebAssembly.instantiate(code, imports)).instance.exports; } };
}
