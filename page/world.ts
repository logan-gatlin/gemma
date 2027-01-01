import type { Gift } from "../src/ferry.ts";
import { denied, refusal, served } from "../src/reach.ts";
import { unpack } from "./facts.ts";
import { engine, shared as base, words } from "gemma:parts";
import type { Table } from "../libraries/core/index.ts";
import type { NodeSignature } from "../src/signatures.ts";
import type { Stream } from "../src/audio.ts";
import type { Canvas, Core, Disk, Dispatch, Entry, Files, Given, Order, Registering, Weaver } from "../src/types.ts";
import { AsyncLocalStorage, Atoms, Buffer, Bun, makeProcess, ports as joined, realmOf, scopeOf, sources, came, missing, stirred, wall, type Asset, type Joined, type Missed, type Realm } from "./shims.ts";
import { stand } from "./stand.ts";
import { weaver } from "./weaver.ts";

type Ground = Realm | typeof globalThis;
export type Grounds = readonly [outer: Ground, self: Ground, memory: typeof Memory, bun: typeof Bun, process: ReturnType<typeof makeProcess>, buffer: typeof Buffer, atoms: typeof Atoms, require: (name: string) => unknown];
export type Decode = (bytes: Uint8Array<ArrayBuffer>, most: number) => Promise<{ readonly width: number; readonly height: number; readonly data: Uint8Array }>;
export interface Kit {
  original?(stack: string): string;
  readonly helpers: Table<readonly [mark: string, begin: (...given: Grounds) => unknown]>; readonly weave: Weaver["weave"];
  nodes(...given: readonly [...Grounds, ...words: unknown[]]): { readonly graphics: Files; readonly kinds: readonly NonNullable<Parameters<Dispatch>[1]>["default"][] };
}
export interface Scene { readonly versions?: Table<string>; readonly away?: readonly string[]; readonly kinds: Table<number>; readonly signatures: Table<NodeSignature>; readonly live: readonly [ids: readonly string[], entries: readonly Entry[], hz: number]; readonly shown: readonly [id: string, port: string] }
interface Outlook extends Pick<Disk, "opened">, Pick<Given, "using" | "addressed"> { give?(gifts: readonly Gift[], blocks: readonly Uint8Array[]): void; play?(streams: readonly Stream[], blocks: readonly Float32Array[]): void; readonly sound?: Parameters<typeof stand>[0]["sound"]; readonly parts: Kit; readonly asset: Asset; readonly recorded: Table<Uint8Array>; heard?(controls: readonly string[]): void; publish?(name: string, value: unknown): void; less?(kind: string, said: string): void; foresee?(codes: readonly string[]): void }
interface Home extends Outlook { readonly inputs: Map<string, unknown>; resolve(path: string): string }
interface Heard { readonly controls: readonly string[]; readonly fresh: readonly string[] }
interface Went { readonly gifts?: readonly Gift[]; readonly audio?: readonly Stream[]; readonly separate?: boolean; readonly steps: number; readonly pending?: boolean; readonly reached: boolean; readonly held: string | null; readonly time: number; readonly next: number | null; readonly running: boolean; readonly watched?: Heard | null; readonly published?: readonly (readonly [string, unknown])[] }
interface Hung { done?: () => void; handle: unknown; ticket: (() => boolean | undefined) | null; waits: boolean; lit: boolean }
export type World = ReturnType<ReturnType<typeof worlds>>;

const longest = 90_000, patience = 12;

class Memory extends ArrayBuffer {}

export function worlds(shared: Asset, decode: Decode, webgpu: () => unknown, mode: "page" | "rehearsal") {
  const homes = new Map<number, Asset>(), asset: Asset = (path, whole) => {
    const [, home, file] = /^\/at\/(\d+)\/(.*)$/s.exec(path) ?? [], own = homes.get(Number(home));
    return home ? own?.(file, whole) ?? own?.("/" + file, whole) : shared(path);
  };
  const builtin = sources({ asset, webgpu, mode }), process = makeProcess(builtin), far = new Map<string, ReturnType<Joined["channel"]>[0]>(), { channel, settled } = joined();
  const given = (outer: Ground, self: Ground, require: Grounds[7] = builtin): Grounds => [outer, self, Memory, Bun, process, Buffer, Atoms, require];

  function helped({ parts: { helpers }, foresee }: Outlook, url: string | URL, core: Core) {
    const [mark, begin] = helpers[new URL(url).pathname];
    let there = far.get(mark);
    if (!there) {
      const [near, own] = channel(), scope = scopeOf(own);
      Reflect.set(scope, Symbol.for("gemma.foresee"), foresee);
      begin(...given(scope, scope, name => name === "@gemma/core" ? core : builtin(name)));
      far.set(mark, there = near);
    }
    const [near, port] = channel();
    there.postMessage({ port });
    return near;
  }

  function instance(hz: number, kinds: Scene["kinds"], requests: readonly Registering[], own: Home) {
    const files = sources({ asset: (path, whole) => asset(path, whole) ?? own.asset(path, whole), webgpu, mode }), outer = realmOf(), ports: ReturnType<typeof helped>[] = [];
    outer.Date = class extends Date {};
    outer.performance = new Proxy({}, {
      get(local, key) {
        if (Object.hasOwn(local, key)) return Reflect.get(local, key);
        const value = Reflect.get(performance, key);
        return typeof value === "function" ? value.bind(performance) : value;
      },
    });
    const { clock, telling } = base(...given(outer, outer)), clocks = clock(AsyncLocalStorage);
    const { core, ui, ...parts } = engine(...given(outer, outer));
    outer[Symbol.for("gemma.core")] = core;
    outer[Symbol.for("gemma.image")] = decode;
    outer[Symbol.for("gemma.less")] = own.less;
    outer[Symbol.for("gemma.foresee")] = own.foresee;
    outer[Symbol.for("gemma.connect")] = (url: string | URL) => {
      const port = helped(own, url, core);
      ports.push(port);
      return port;
    };
    let made: ReturnType<Kit["nodes"]> | undefined;
    const packed = () => made ??= own.parts.nodes(...given(outer, outer, name => name === "@gemma/core" ? core : files(name)), ...words.map(name => core[name]));
    const rehearsal = mode === "rehearsal";
    const stamps = new WeakMap<object, string>();
    let serial = 0;
    const bench = stand({
      stamp: mode === "page" ? path => {
        const bytes = asset(path) ?? own.asset(path);
        if (!bytes) return "";
        if (!stamps.has(bytes)) stamps.set(bytes, String(++serial));
        return stamps.get(bytes)!;
      } : undefined,
      load: name => parts[name], core, clocks, telling: telling({ budget: () => 2000, here: () => "/gemma/", original: own.parts.original }), wall, resolve: own.resolve, inputs: own.inputs, mute: rehearsal, denied, defaultHz: hz, weaver: weaver((names, text) => own.parts.weave(names, text)), toolkit: ui,
      graphics: file => packed().graphics[file], opened: own.opened, sound: own.sound, addressed: own.addressed, using: rehearsal ? (id, sender) => own.using?.(id, sender) : undefined,
      recording: id => own.recorded[id ?? ""] ?? null,
    });
    function ask(request: Order) {
      if (request[0] !== "register") return bench.ask(request);
      return bench.ask(request, { default: packed().kinds[kinds[request[1]]] });
    }
    for (const request of requests) ask(request);
    return {
      revise(scene: Scene, parts: Kit, versions: Table<string>) {
        if (parts.nodes !== own.parts.nodes) made = undefined;
        Object.assign(own, { parts });
        kinds = scene.kinds;
        for (const kind of Object.keys(kinds)) if (!versions[kind] || versions[kind] !== scene.versions?.[kind])
          ask(["register", kind, "", kind, scene.signatures[kind]]);
      },
      ask, awake: () => packed().graphics["pass.ts"].awake(), building: () => packed().graphics["pass.ts"].building(),
      async close() {
        try { await bench.close(); }
        finally { for (const port of ports) port.close(); }
      },
    };
  }

  let opened = 0;
  return ({ kinds, signatures, live: [ids, entries, hz], shown, away, versions = {} }: Scene, given: Outlook) => {
    const home = ++opened, own: Home = { ...given, inputs: new Map(), resolve: path =>
      /^\/(at|made)\//.test(path) ? path : `/at/${home}/${path.replace(/^\//, "")}` };
    homes.set(home, own.asset);
    const { ask, awake, building, close, revise } = instance(hz, kinds, Object.keys(kinds).map(kind => ["register", kind, "", kind, signatures[kind]]), own), hung: Hung = { handle: null, ticket: null, waits: false, lit: false };
    let generation = 0;
    let late: { readonly went: Went; readonly missed: Missed } | null = null;
    const hear = ({ controls, fresh }: Heard) => {
      own.heard?.(controls);
      const refused = fresh.filter(name => !served(name));
      if (refused.length) ask(["touch", refused.map(name => [name, null, refusal([name])] as const)]);
    };
    if (mode === "page" && away) ask(["installUi", null, true]);
    ask(["live", ids, entries, hz, away]);
    function settings(live: Scene["live"], next = versions) {
      const previous = new Map(entries.map(step => [step.id, step]));
      const changed = live[1].filter(step => versions[step.kind] !== next[step.kind] || JSON.stringify(previous.get(step.id)) !== JSON.stringify(step));
      ask(["live", live[0], changed, live[2], away]);
      entries = live[1];
      versions = next;
      late = null;
    }
    return {
      hz, awake, ask, settings,
      update(scene: Scene, parts: Kit) {
        revise(scene, parts, versions);
        away = scene.away;
        settings(scene.live, scene.versions ?? {});
        shown = scene.shown;
        ask(["reload"]);
      },
      async close() {
        generation++;
        try { await close(); }
        finally { homes.delete(home); }
      },
      touch(control: string, value: unknown) {
        value = unpack(control, value);
        own.inputs.set(control, value);
        ask(["touch", [[control, value]]]);
      },
      async advance(time: number, exact: boolean) {
        const started = generation;
        for (const end = wall() + (exact ? longest : patience); ;) {
          const rest = () => Math.max(0, end - wall());
          if (late && !await came(late.missed, rest()) && !exact && !building()) return late.went;
          await settled(rest());
          if (started !== generation) return;
          const over = !rest(), reply = ask(["advance", time, { limit: 1, mode: mode === "rehearsal" && !away ? "rehearsal" : "live", hold: exact }]) as string | { json: string; blocks: (Float32Array | Uint8Array)[] };
          const went = JSON.parse(typeof reply === "string" ? reply : reply.json) as Went | string;
          if (typeof reply !== "string" && typeof went !== "string") {
            const count = reply.blocks.length - (went.gifts?.length ?? 0);
            if (went.audio) own.play?.(went.audio, reply.blocks.slice(0, count) as Float32Array[]);
            if (went.gifts) own.give?.(went.gifts, reply.blocks.slice(count) as Uint8Array[]);
          }
          const missed = missing(), held = typeof went === "string" ? went : went.held;
          late = null;
          if (typeof went !== "string") {
            if (went.watched) hear(went.watched);
            for (const [name, value] of went.published ?? []) own.publish?.(name, value);
            if (went.pending && !(went.separate && went.reached && (went.steps || over))) { await stirred(went.separate ? 1 : 8); continue; }
            if (missed && held !== null) late = { went, missed };
            if (went.reached || over && !exact) return went;
          }
          if (over && held !== null) throw held;
          if (held !== null && !late) await stirred(Math.min(16, rest()));
        }
      },
      restart() {
        generation++;
        late = null;
        ask(["reset"]);
      },
      async rehearse(onto: Canvas) {
        const end = wall() + longest;
        for (;;) {
          try {
            this.hang(onto);
            return;
          } catch (error) {
            const wait = missing();
            if (!wait || (error as { passing?: string })?.passing !== "late" || wall() >= end || !await came(wait, end - wall())) throw error;
          }
        }
      },
      hang(onto: Canvas, picture = shown, done?: () => void) {
        if (this.hanging && hung.ticket) return false;
        const { handle, ticket, empty } = ask(["hang", ...picture, onto, hung.handle]) as Partial<Hung> & { empty?: boolean };
        if (empty && away) this.dim();
        hung.waits = !!handle;
        if (ticket) Object.assign(hung, { handle, ticket, done });
        return !handle;
      },
      get hanging() {
        const done = hung.ticket?.();
        if (done === undefined) return hung.waits;
        if (done) hung.done?.();
        Object.assign(hung, { done: undefined, ticket: null, waits: false, lit: done, handle: done ? hung.handle : null });
        return false;
      },
      dim() { Object.assign(hung, { handle: null, ticket: null, waits: false, lit: false }); },
      rest() { ask(["rest"]); },
      get lit() { return hung.lit; },
      get held() { return ask(["held"]) as number; },
      get draws() { return ask(["draws", ...shown]) as boolean | null; },
      get faults(): Table<string> { return JSON.parse(ask(["faults"]) as string); },
    };
  };
}
