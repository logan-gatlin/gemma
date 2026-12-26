import { engine, shared as base, words } from "gemma:parts";
import type { Table } from "../libraries/core/index.ts";
import type { Canvas, Clocks, Core, Disk, Dispatch, Entry, Files, Order, Registering, Weaver } from "../src/types.ts";
import { AsyncLocalStorage, Atoms, Buffer, Bun, makeProcess, ports as joined, realmOf, scopeOf, sources, came, missing, stirred, wall, type Asset, type Joined, type Missed, type Realm } from "./shims.ts";
import { stand } from "./stand.ts";
import { weaver } from "./weaver.ts";

type Ground = Realm | typeof globalThis;
export type Grounds = readonly [outer: Ground, self: Ground, memory: typeof Memory, bun: typeof Bun, process: ReturnType<typeof makeProcess>, buffer: typeof Buffer, atoms: typeof Atoms, require: (name: string) => unknown];
export type Decode = (bytes: Uint8Array<ArrayBuffer>, most: number) => Promise<{ readonly width: number; readonly height: number; readonly data: Uint8Array }>;
export interface Kit {
  readonly helpers: Table<readonly [mark: string, begin: (...given: Grounds) => unknown]>; readonly weave: Weaver["weave"];
  nodes(...given: readonly [...Grounds, ...words: unknown[]]): { readonly graphics: Files; readonly kinds: readonly NonNullable<Parameters<Dispatch>[1]>["default"][] };
}
export interface Scene { readonly kinds: Table<number>; readonly live: readonly [ids: readonly string[], entries: readonly Entry[], hz: number]; readonly shown: readonly [id: string, port: string] }
interface Outlook extends Pick<Disk, "opened"> { readonly parts: Kit; readonly asset: Asset; readonly recorded: Table<Uint8Array>; heard?(controls: readonly string[]): void; drives?(name: string, value: unknown): void; less?(kind: string, said: string): void; foresee?(codes: readonly string[]): void }
interface Home extends Outlook { resolve(path: string): string }
interface Heard { readonly controls: readonly string[]; readonly fresh: readonly string[] }
interface Went { readonly reached: boolean; readonly held: string | null; readonly time: number; readonly next: number | null; readonly running: boolean; readonly watched?: Heard | null; readonly driven: readonly Table<unknown>[] }
interface Hung { handle: unknown; ticket: (() => boolean | undefined) | null; waits: boolean; lit: boolean }
export type World = ReturnType<ReturnType<typeof worlds>>;

const VALUE = "Page value ", FACTS = ["Frame rate", "Page area", "Pointer", "Preferences", "Scroll"], longest = 90_000, patience = 12;
const denied = {
  openFilm: "A web page can't play films yet", openLive: "A web page can't show cameras and screens yet",
  openSound: "A web page can't hear sounds yet", listen: "A web page can't hear sounds yet",
};
const refusal = (control: string) => / on port \d+$/.test(control) ? "A web page can't open network sockets" : "A web page can't reach devices yet";

class Memory extends ArrayBuffer {}
let time: Clocks | undefined;

export function worlds(shared: Asset, decode: Decode, webgpu: () => unknown, mode: "page" | "rehearsal") {
  const homes = new Map<number, Asset>(), asset: Asset = (path, whole) => {
    const [, home, file] = /^\/at\/(\d+)\/(.*)$/s.exec(path) ?? [], own = homes.get(Number(home));
    return home ? own?.(file, whole) ?? own?.("/" + file, whole) : shared(path);
  };
  const realm = globalThis, builtin = sources({ asset, webgpu, mode }), process = makeProcess(builtin), far = new Map<string, ReturnType<Joined["channel"]>[0]>(), { channel, settled } = joined();
  const given = (outer: Ground, self: Ground, require: Grounds[7] = builtin): Grounds => [outer, self, Memory, Bun, process, Buffer, Atoms, require];
  const { clock, telling } = base(...given(realm, realm)), told = telling({ budget: () => 2000, here: () => "/gemma/" }), clocks = time ??= clock(AsyncLocalStorage);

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
    const files = sources({ asset: (path, whole) => asset(path, whole) ?? own.asset(path, whole), webgpu, mode }), outer = realmOf(), ports: ReturnType<typeof helped>[] = [], { core, ui, ...parts } = engine(...given(outer, outer));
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
    const bench = stand({
      load: name => parts[name], core, clocks, telling: told, wall, resolve: own.resolve, denied, defaultHz: hz, weaver: weaver(own.parts.weave), toolkit: ui, channel,
      graphics: file => packed().graphics[file], opened: own.opened,
      another: requests => instance(hz, kinds, requests, own),
      recording: id => own.recorded[id ?? ""] ?? null,
    });
    function ask(request: Order) {
      if (request[0] !== "register") return bench.ask(request);
      bench.ask(["clearDefinition"]);
      return bench.ask(request, { default: packed().kinds[kinds[request[1]]] });
    }
    for (const request of requests) ask(request);
    return {
      ask, awake: () => packed().graphics["pass.ts"].awake(), building: () => packed().graphics["pass.ts"].building(),
      close() {
        bench.close();
        for (const port of ports) port.close();
      },
    };
  }

  let opened = 0;
  return ({ kinds, live: [ids, entries, hz], shown }: Scene, given: Outlook) => {
    const home = ++opened, own: Home = { ...given, resolve: path => {
      const file = path.trim().replace(/^file:\/\//i, "");
      return /^\/(at|made)\//.test(file) ? file : `/at/${home}/${file.replace(/^\//, "")}`;
    } };
    homes.set(home, own.asset);
    const { ask, awake, building, close } = instance(hz, kinds, Object.keys(kinds).map(kind => ["register", kind, "", kind]), own), hung: Hung = { handle: null, ticket: null, waits: false, lit: false }, now = new Map<string, unknown>();
    let ready = false, late: { readonly went: Went; readonly missed: Missed } | null = null;
    const offer = (controls: readonly string[]) => {
      const news = controls.flatMap((control): (readonly [control: string, value: unknown, trouble: string | null])[] => now.has(control) ? [[control, now.get(control), null]] : FACTS.includes(control) || control.startsWith(VALUE) ? [] : [[control, null, refusal(control)]]);
      if (news.length) ask(["touch", news]);
    };
    const drive = (said: Table<unknown>) => {
      for (const [control, value] of Object.entries(said)) {
        if (control.startsWith(VALUE)) own.drives?.(control.slice(VALUE.length), value);
        else ask(["touch", [[control, null, refusal(control)]]]);
      }
    };
    const hear = ({ controls, fresh }: Heard) => {
      own.heard?.(controls);
      offer(fresh);
    };
    ask(["live", ids, entries, hz]);
    return {
      hz, awake,
      close() {
        homes.delete(home);
        close();
      },
      async listen() {
        const controls = JSON.parse(await Promise.race([ask(["listen"]) as Promise<string>, new Promise<string>(done => setTimeout(done, 100, "[]"))]));
        ready = true;
        hear({ controls, fresh: controls });
      },
      touch(control: string, value: unknown) {
        now.set(control, value);
        if (ready) offer([control]);
      },
      async advance(time: number, exact: boolean) {
        for (const end = wall() + (exact ? longest : patience); ;) {
          const rest = () => Math.max(0, end - wall());
          if (late && !await came(late.missed, rest()) && !exact && !building()) return late.went;
          await settled(rest());
          if (!ready) await this.listen();
          const over = !rest(), went = JSON.parse(ask(["advance", time, { limit: 1, mode: exact ? "exact" : "live", hold: exact || !over || !building() }]) as string) as Went | string;
          const missed = missing(), held = typeof went === "string" ? went : went.held;
          late = null;
          if (typeof went !== "string") {
            if (went.watched) hear(went.watched);
            for (const said of went.driven) drive(said);
            if (missed && held !== null) late = { went, missed };
            if (went.reached || over && !exact) return went;
          }
          if (over && held !== null) throw held;
          if (held !== null && !late) await stirred(Math.min(16, rest()));
        }
      },
      restart() {
        ready = false;
        late = null;
        ask(["reset", []]);
      },
      hang(onto: Canvas, picture = shown) {
        if (this.hanging && hung.ticket) return false;
        const { handle, ticket } = ask(["hang", ...picture, onto, hung.handle]) as Partial<Hung>;
        hung.waits = !!handle;
        if (ticket) Object.assign(hung, { handle, ticket });
        return !handle;
      },
      get hanging() {
        const done = hung.ticket?.();
        if (done === undefined) return hung.waits;
        Object.assign(hung, { ticket: null, waits: false, lit: done, handle: done ? hung.handle : null });
        return false;
      },
      dim() { Object.assign(hung, { handle: null, ticket: null, waits: false, lit: false }); },
      rest() { ask(["rest"]); },
      get lit() { return hung.lit; },
      get held() { return ask(["held"]) as number; },
      gave(id: string, port: string) { return ask(["gave", id, port]); },
      get faults(): Table<string> { return JSON.parse(ask(["faults"]) as string); },
    };
  };
}
