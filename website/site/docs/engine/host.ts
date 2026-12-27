import type { Core, Dispatch, Files as Graphics, Given, Makes, Refusal, Results, Telling } from "../../../../src/types.ts";
import type { Bench, Parts } from "../../../../page/stand.js";
import type { Calls, Commands, Files, Frame, Note, Request } from "./api.js";
import type { Canvas, CardInfo, Layout } from "./view.js";
import type { Picture, Size } from "../monitor.js";
import type { Trace } from "./trace.js";
import type { width as measure } from "./width.js";
import { bridge } from "./bridge.js";

interface Resources extends Pick<Parameters<typeof sources>[0], "memory"> {
  get(place: string): string | null;
  get(place: string, type: "arraybuffer"): ArrayBuffer | null;
  width: typeof measure;
  webgpu?(): unknown;
}
interface Library { exports: Files; nodes: Files }
interface Engine { files: Files; libraries: Record<string, Library>; prelude: string; toolkit: string; plain: string; endless: string }
interface Modules extends Parts { clock: typeof import("../../../../src/clock.ts").default; telling: typeof import("../../../../src/telling.ts").default }
type Script = ReturnType<typeof compiled>;
type Definition = NonNullable<Parameters<Dispatch>[1]>["default"];
type Notes = Map<string, Trace>;
type Port = ReturnType<typeof channel>[0];
type Program = (...globals: unknown[]) => (...given: unknown[]) => void;
interface Host extends Bench {
  notes: Notes; facts: Map<string, CardInfo>; threads: Bench[]; leaves: Uint8Array[];
  around: ReturnType<typeof outside>; windows: Map<string, Size & { bytes: Uint8Array }>;
  handle(request: Request): unknown;
}
type Block = ArrayBufferView | { file: { bytes: Uint8Array } };
function written(value: unknown): string {
  if (typeof value !== "string") throw new Error("Expected an engine reply");
  return value;
}
function packed(value: unknown): value is { json: string; blocks: Block[] } {
  return !!value && typeof value === "object" && "json" in value && "blocks" in value;
}
import { outside } from "./outside.js";
import { AsyncLocalStorage, Atoms, Buffer, channel, makeProcess, path, realmOf, scopeOf, sources, stirred } from "../../../../page/shims.js";
import { stand } from "../../../../page/stand.js";
import { compiled } from "./script.js";
import { brief, tracer } from "./trace.js";

const realm = globalThis, encoder = new TextEncoder(), decoder = new TextDecoder(), ENGINE = "gemma/";
const wall = performance.now.bind(performance);

Error.stackTraceLimit = 40;

export function host({ get, width, memory, webgpu = () => { throw new Error("This browser has no WebGPU"); } }: Resources) {
  const traces = tracer();
  const packs = new Map<string, Engine | Files>(), codes = new Map<string, { code: string; made: Script; late: Map<string, Script> }>(), own = new Map<string, string>();

  function pack(name: "engine"): Engine;
  function pack(name: string): Files;
  function pack(name: string) {
    if (!packs.has(name)) packs.set(name, JSON.parse(get(name + ".json")!));
    return packs.get(name)!;
  }

  const engine = pack("engine"), libraries = engine.libraries;

  function text(file: string) {
    if (own.has(file)) return own.get(file);
    if (!file.startsWith(ENGINE)) return null;
    const inner = file.slice(ENGINE.length), [, library] = /^libraries\/([^/]+)\//.exec(inner) ?? [];
    return library && library !== "core" ? pack("library-" + library)[inner] : engine.files[inner];
  }

  const main = ENGINE + "libraries/core/index.ts";

  function located(name: string, from: string) {
    if (name === "@gemma/core") return main;
    const [, library, inner] = /^@gemma\/([^/#]+)(?:\/(.+))?$/.exec(name) ?? [];
    if (library) {
      const open = libraries[library]?.exports[inner ? "./" + inner : "."];
      return ENGINE + "libraries/" + library + "/" + (open ?? inner ?? "index.ts").replace(/^\.\//, "");
    }
    if (name.startsWith(".")) return path.normalize(path.join(path.dirname(from), name));
    return null;
  }

  const asset = (url: string) => url.includes(ENGINE) ? get(url.replace(/^.*gemma\/libraries\//, "libraries/"), "arraybuffer") : /^\/?assets\/[^?#]+$/.test(path.normalize(url)) ? get("../docs/" + path.normalize(url).replace(/^\//, ""), "arraybuffer") : null;
  const builtin = sources({ asset, webgpu, memory });
  const process = makeProcess(builtin);

  class World {
    declare outer: object;
    declare self?: object;
    declare modules: Map<string, Record<string, unknown>>;
    declare words: string[];
    declare cores: Map<string, Core>;
    declare waits: Map<string, (() => void)[]>;
    declare around: ReturnType<typeof outside>;
    constructor(outer: object = realmOf()) {
      this.outer = outer;
      this.modules = new Map();
      this.words = ["Date", "performance"];
      this.cores = new Map();
      this.waits = new Map();
      this.around = outside(asset);
    }

    core(file: string) {
      const core = this.modules.get(main)!;
      if (!core.gp || typeof core.gp !== "object") throw new Error("Missing drawing tools");
      if (!this.cores.has(file)) this.cores.set(file, Object.create(core, { gp: { value: traces.watched(core.gp, file), enumerable: true } }));
      return this.cores.get(file);
    }

    run(file: string, code: string) {
      if (codes.get(file)?.code !== code) codes.set(file, { code, made: compiled(code), late: new Map() });
      const known = codes.get(file)!, exports: Record<string, unknown> = Object.create(null), share = (name: string, get: () => unknown) => Object.defineProperty(exports, name, { enumerable: true, configurable: true, get });
      const require = (name: string) => this.require(name, file), waits: (() => void)[] = [];
      this.modules.set(file, exports);
      this.waits.set(file, waits);
      try {
        let { made } = known;
        const late = made.needs.filter(name => { require(name); return this.waits.has(located(name, file)!); }), key = late.join();
        if (late.length) made = known.late.get(key) ?? known.late.set(key, compiled(code, new Set(late))).get(key)!;
        const names = ["globalThis", "$exports", "$require", "$load", "$meta", "$share", "$pass", "$late", "Bun", "process", "Buffer", "Atomics", "self"];
        const start: Program = (0, eval)(`(function (${this.words.join(", ")}) {"use strict"; return function (${names.join(", ")}) { ${made.code}\n}})\n//# sourceURL=${file.startsWith(ENGINE) ? file : "./" + file}`);
        start(...this.words.map(word => Reflect.get(this.outer, word)))(this.outer, exports, require, async (name: string) => require(name), { url: "file:///" + file, main: false }, share,
          (from: Record<string, unknown>) => { for (const name in from) if (name !== "default") share(name, () => from[name]); }, (name: string, set: (module: object | undefined) => void) => {
            const from = located(name, file)!;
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

    require(name: "@gemma/core", from: string): Core;
    require<K extends keyof Graphics>(name: `@gemma/graphics/${K}`, from: string): Graphics[K];
    require(name: string, from: string): unknown;
    require(name: string, from: string): unknown {
      const file = located(name, from);
      if (!file) return builtin(name);
      if (name === "@gemma/core" && own.has(from) && this.modules.has(file)) return this.core(from);
      if (!this.modules.has(file)) {
        const code = text(file);
        if (typeof code !== "string") throw new Error(`Cannot find module '${name}' from '${from}'`);
        this.run(file, code);
      }
      const module = this.modules.get(file)!;
      return name === "@gemma/ui" && own.has(from) ? traces.watched(module, from) : module;
    }

    module<K extends keyof Modules>(name: K): Modules[K] {
      const loaded = this.require("./" + name + ".ts", ENGINE + "src/nodes.ts");
      if (!loaded || typeof loaded !== "object") throw new Error("Missing engine module " + name);
      return Reflect.get(loaded, "default");
    }

    prelude(source: string, api: Core) {
      const names = source.slice(source.indexOf("{") + 1, source.indexOf("}")).match(/\w+/g)!;
      for (const name of names) Reflect.set(this.outer, name, Reflect.get(api, name));
      this.words.push(...names);
    }
  }

  const shared = new World(realm);
  const telling = shared.module("telling")({ budget: () => 2000, here: () => ENGINE });

  const stacked = (error: unknown) => {
    try {
      if (error instanceof Error && typeof error.stack === "string") error.stack = `${error}\n` + error.stack.split("\n").map(line => /^(?: *at (?:(.*) \()?|(.*)@)?(\.\/[^@()]*:\d+:\d+)\)?$/.exec(line)).filter(match => match !== null).map(([, first, second, place, name = first ?? second]) => name ? `    at ${name} (${place})` : `    at ${place}`).join("\n");
    } catch {}
    return error;
  };
  const tell: Telling["explain"] = (error, locate) => telling.explain(stacked(error), locate);

  const homes = new Map<string, string>();

  function observed(make: Makes, notes: Notes): Makes {
    return { ...make, cards(api) {
      return make.cards({ ...api, seen(step, ...args) {
        const sample = api.seen(step, ...args), note = step && notes.get(step.kind);
        if (step && note && sample?.inputs) {
          const memory = step.spread.length ? sample.memory : sample.previous?.state;
          note.got = api.bundler(step.def.names)(api.lists.bare(sample.inputs));
          note.gave = api.lists.bare(Object.assign({}, memory, sample.value));
        }
        return sample;
      } });
    } };
  }

  function noted(note: Trace, file: string, core: Core, node: Definition) {
    const { execute, display } = node, { reads } = note, own = { ...node };
    const read = <T>(given: T) => traces.read(given, file, reads);
    const fail = (error: unknown): never => {
      note.fell = traces.lines(error, file);
      throw error;
    };
    if (typeof execute === "function") own.execute = new Proxy(execute, { apply(fn, self, [given, last]) {
      note.fell = undefined;
      try {
        const answer: unknown = fn.call(self, read(given), last);
        if (answer instanceof Promise) return answer.catch(fail);
        if (answer && typeof answer === "object" && "next" in answer && typeof answer.next === "function" && Object.prototype.toString.call(fn) === "[object AsyncGeneratorFunction]") {
          const next = answer.next.bind(answer);
          answer.next = (value: unknown) => next(read(value)).catch(fail);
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

  const helpers = new Map<string, Port>();
  function helped(url: string|URL) {
    const file = decodeURIComponent(String(url)).replace(/^file:\/\/\//, "");
    if (!helpers.has(file)) {
      const [near, far] = channel(), world = new World(scopeOf(far));
      world.self = world.outer;
      world.require("./" + path.basename(file), file);
      helpers.set(file, near);
    }
    const [near, far] = channel();
    helpers.get(file)!.postMessage({ port: far });
    return near;
  }

  let begun: Extract<Request, readonly ["init", object]>;
  function instance(): Host {
    const world = new World(), { outer, around } = world, facts = new Map<string, CardInfo>(), notes: Notes = new Map(), ports: Port[] = [];
    function load<K extends keyof Parts>(name: K): Parts[K];
    function load(name: keyof Parts) {
      if (name !== "factories") return world.module(name);
      const make = world.module(name);
      return (budget: number) => observed(make(budget), notes);
    }
    Object.assign(outer, { Date: class extends Date {}, performance: { now: wall, timeOrigin: performance.timeOrigin } });
    const clocks = world.module("clock")(AsyncLocalStorage);
    const api = world.require("@gemma/core", "");
    Reflect.set(outer, Symbol.for("gemma.core"), api);
    Reflect.set(outer, Symbol.for("gemma.connect"), (url: string | URL) => {
      ports.push(helped(url));
      return ports.at(-1);
    });
    let bench: ReturnType<typeof stand>;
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
            load, core: api, clocks, telling: { ...telling, explain: tell }, wall, inputs: around.inputs, office: around.office, defaultHz: arg.defaultHz,
            toolkit: motion => traces.toolkit((world.run(ENGINE + "src/ui.ts", engine.toolkit).default as NonNullable<Given["toolkit"]>)(motion)), toolkitText: () => engine.plain,
            graphics: file => world.require(`@gemma/graphics/${file}`, ENGINE + "src/nodes.ts"),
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
          const node = world.run(file, request[2]).default as Definition;
          const note: Trace = { reads: {} };
          if (arg !== "given") notes.set(arg, note);
          const watched = arg !== "given" && own.has(file) && node && typeof node === "object";
          const known = bench.ask(request, { default: watched ? noted(note, file, api, node) : node });
          facts.set(arg, JSON.parse(written(known)));
          return known;
        }
        const result = bench.ask(request);
        if (op === "advance" || op === "play") around.hear(JSON.parse(written(result)));
        return result;
      },
    };
  }

  let wasm: ReturnType<typeof bridge>, parts: Uint8Array[] = [];
  const instances: (Host | null)[] = [];
  const bytes = (at: number, size: number) => wasm.bytes(at, size);
  const imports = {
    page: {
      open: () => instances.push(instance()) - 1,
      close(engine: number) {
        instances[engine]!.close();
        instances[engine] = null;
      },
      exchange(engine: number, at: number, size: number, places: number, count: number) {
        const request: Request & unknown[] = JSON.parse(decoder.decode(bytes(at, size)));
        const spots = new Uint32Array(wasm.memory.buffer.slice(places, places + 8 * count));
        const blocks = Array.from({ length: count }, (_, i) => bytes(spots[2 * i], spots[2 * i + 1]).slice());
        if (count) request.push(blocks);
        try {
          const result = instances[engine]!.handle(request);
          if (ArrayBuffer.isView(result)) {
            parts = [new Uint8Array(result.buffer, result.byteOffset, result.byteLength)];
            return (result instanceof Float32Array ? "f" : "b").charCodeAt(0);
          }
          const { json, blocks } = packed(result) ? result : { json: written(result ?? "null"), blocks: [] };
          parts = [encoder.encode(json.toWellFormed()), ...blocks.map(block => "file" in block ? block.file.bytes : new Uint8Array(block.buffer, block.byteOffset, block.byteLength))];
          return "j".charCodeAt(0);
        } catch (error) {
          parts = [encoder.encode(JSON.stringify(tell(error)).toWellFormed())];
          return "e".charCodeAt(0);
        }
      },
      parts: () => parts.length,
      size: (part: number) => parts[part].length,
      take: (part: number, to: number) => bytes(to, parts[part].length).set(parts[part]),
      width: (at: number, long: number, ...look: [number, number, number]) => width(decoder.decode(bytes(at, long)), ...look),
    },
  };

  const ask = <K extends keyof Commands>(name: K, ...given: Parameters<Commands[K]>) => wasm.send(name, ...given);

  function source(kind: string) {
    const [, library, node] = /^@gemma\/([^#]+)#(.+)$/.exec(kind) ?? [];
    if (!library) {
      const [, pack, name] = /^([^#]+)#(.+)$/.exec(kind) ?? [];
      if (!pack) return own.get(kind + ".js");
      const data: { gemma?: Library } = JSON.parse(own.get(`libraries/${pack}/package.json`) ?? "{}"), place = data.gemma?.nodes[name];
      if (!place) return undefined;
      homes.set(kind, path.join("libraries", pack, place));
      return own.get(homes.get(kind)!);
    }
    const file = ENGINE + path.join("libraries", library, libraries[library].nodes[node]);
    homes.set(kind, file);
    return text(file) ?? undefined;
  }

  function framed(stage: number, ids: string[], whole: boolean): Frame {
    const known = instances.length, frame = ask("frame", stage, ids, whole);
    homesOf.get(stage)!.push(...instances.slice(known).filter(one => one !== null));
    const prints = Object.fromEntries(frame.prints.map(print => [print, wasm.picture(stage, print)]));
    return { ...frame, prints };
  }

  const homesOf = new Map<number, Host[]>(), layouts = new Map<string, string>(), told = new Map<string, string>(), panelViews = new Map<string, string>();

  function laid(stage: number, ids: string[], titles: Files) {
    const fresh: Record<string, Layout> = {};
    for (const id of ids) {
      const layout = ask("card", stage, id, titles[id] ?? id), key = stage + ":" + id, text = JSON.stringify(layout);
      if (layouts.get(key) !== text) {
        layouts.set(key, text);
        fresh[id] = layout;
      }
    }
    return fresh;
  }

  function boarded(stage: number, titles: Files) {
    const panelView = ask("pieces", stage, titles), text = JSON.stringify(panelView), key = stage + ":";
    if (!panelView || panelViews.get(key) === text) return undefined;
    panelViews.set(key, text);
    return panelView;
  }

  function windowed({ windows }: Host) {
    const fresh: Record<string, Picture | null> = {};
    for (const [id, { bytes, width, height }] of windows) {
      const head = new Int32Array(bytes.buffer, 0, 2), slot = head[1] & 3, wide = 64 * Math.ceil(width / 64), size = 4 * wide * height;
      if (head[0] === head[1]) continue;
      [, head[0]] = head;
      fresh[id] = slot === 3 ? null : { width, height, wide, bytes: bytes.slice(64 + slot * size, 64 + (slot + 1) * size) };
    }
    return fresh;
  }

  function noticed(stage: number) {
    const fresh: Record<string, Note> = {};
    const homes = homesOf.get(stage)!.flatMap(home => [home, ...home.threads.filter((thread): thread is Host => "notes" in thread)]);
    for (const [kind, { got, gave }] of homes[0].notes) {
      const all = homes.map(({ notes }) => notes.get(kind)).filter(note => !!note), reads: Trace["reads"] = {}, parts = Object.assign({}, ...all.map(({ parts }) => parts));
      for (const { reads: some } of all) for (const key in some) reads[key] = [...new Set([...reads[key] ?? [], ...some[key]])];
      const values = (part: Results = {}) => Object.fromEntries(Object.entries(part).map(([key, value]) => [key, brief(value)]));
      const note = { got: values(got), gave: gave && Object.values(gave).every(value => value === null) ? null : values(gave), reads, parts, fell: all.flatMap(({ fell }) => fell ?? []) }, key = stage + ":" + kind, text = JSON.stringify(note);
      if (told.get(key) !== text) {
        told.set(key, text);
        fresh[kind] = JSON.parse(text);
      }
    }
    return fresh;
  }

  const calls: Calls = {
    graph: (...args) => ask("graph", ...args),
    advance: (...args) => ask("advance", ...args),
    act: (...args) => ask("act", ...args),
    values: (...args) => ask("values", ...args),
    reset: (...args) => ask("reset", ...args),
    fit: (...args) => ask("fit", ...args),
    word: (...args) => ask("word", ...args),
    card: (...args) => ask("card", ...args),
    lead: (...args) => ask("lead", ...args),
    panel: (...args) => ask("panel", ...args),
    fittings: () => ask("fittings"),
    terminals: (...args) => ask("terminals", ...args),
    open(kinds, files, graph) {
      for (const [file, code] of Object.entries(files)) own.set(file, code);
      const { stage, wrong } = ask("open", engine.prelude, kinds.map(kind => [kind, source(kind) ?? ""])), home = instances.at(-1)!;
      homesOf.set(stage, [home]);
      if (Object.keys(wrong).length) return { stage, faults: wrong };
      return { stage, faults: wrong, facts: Object.fromEntries(home.facts), ...ask("graph", stage, graph) };
    },
    async play(stage, time, ids, titles, { limit = 8, mode = "advance", whole = false, patience = 2000 } = {}) {
      if (whole) for (const known of [layouts, told, panelViews]) for (const key of known.keys()) if (key.startsWith(stage + ":")) known.delete(key);
      const [home] = homesOf.get(stage)!, until = wall() + patience;
      let went = ask(mode, stage, time, limit);
      while (went.pending && wall() < until) {
        await home.ask(["settle", mode === "advance" ? until - wall() : 1]);
        went = ask("advance", stage, went.time, 1);
        if (mode !== "advance") break;
      }
      let frame = framed(stage, ids, whole);
      function refresh() {
        const more = framed(stage, ids, false);
        frame = { ...more, ...Object.fromEntries((["displays", "parts", "prints"] as const).map(part => [part, { ...frame[part], ...more[part] }])) };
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
    async knock(stage, page) { return homesOf.get(stage)![0].around.pages.get(page)?.(); },
    turn(stage, control, value) {
      const [home] = homesOf.get(stage)!;
      home.around.inputs.set(control, value);
      home.handle(["touch", [[control, value]]]);
    },
    async check(stage, id, key, text) {
      for (const until = wall() + 4000; wall() < until; await stirred(50)) {
        const answer: "late" | true | Refusal = JSON.parse(written(homesOf.get(stage)![0].handle(["check", id, key, text])));
        if (answer !== "late") return answer;
      }
      return true;
    },
    windows(stage, told, sizes) {
      const [{ windows, leaves, handle }] = homesOf.get(stage)!;
      ask("windows", stage, told);
      for (const id of windows.keys()) if (!sizes[id]) windows.delete(id);
      for (const [id, leaf] of Object.entries<number>(JSON.parse(written(handle(["windows", sizes]))))) {
        windows.set(id, { bytes: leaves[leaf], ...sizes[id] });
        delete leaves[leaf];
      }
    },
    close(stage) {
      homesOf.delete(stage);
      return ask("close", stage);
    },
    source,
    cap: (): Canvas => JSON.parse(written(instances.find(Boolean)!.handle(["portCap"]))),
  };
  return { calls, endless: engine.endless, start: async (code: ArrayBuffer) => { wasm = bridge((await WebAssembly.instantiate(code, imports)).instance); } };
}
