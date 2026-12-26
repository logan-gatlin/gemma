import type nodes from "../src/nodes.ts";
import type lists from "../src/lists.ts";
import type pictures from "../src/pictures.ts";
import type { Dispatch, Given, Makes, Probe, Registering, Reply, Sharing, Sheet, Spawned, Watch } from "../src/types.ts";
import { Atoms, channel, deserialize, placed, serialize } from "./shims.ts";

interface Leaf { readonly file: { readonly bytes: Uint8Array }; readonly at: number; readonly size: number }
export interface Parts extends Omit<Makes, "pictures"> { readonly nodes: typeof nodes; readonly lists: typeof lists; readonly pictures: typeof pictures }
export interface Bench { ask(...request: Parameters<Dispatch>): ReturnType<Dispatch>; close(): void }
interface Surroundings extends Pick<Given, "core" | "clocks" | "toolkit" | "toolkitText" | "graphics" | "programs" | "office" | "denied" | "defaultHz" | "recording">, Partial<Pick<Given, "resolve" | "weaver">> {
  readonly parts: readonly (keyof Makes)[]; readonly telling: Pick<Given, "explain" | "seconds" | "Refused" | "Retold">;
  load<K extends keyof Parts>(name: K): Parts[K]; wall(): number; another(requests: readonly Registering[]): Bench;
}

export function stand({ load, parts, core, clocks, telling: { explain, seconds, Refused, Retold }, wall, toolkit, toolkitText, graphics, programs, office, resolve = path => path, denied, defaultHz, another, recording, weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F } }: Surroundings) {
  const threads: Bench[] = [], leaves: Uint8Array[] = [], limited = !!toolkitText;
  const watch: Watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit: run => run(), starved: 0, rested: 0, awaited: null, waits: null, hear() {}, starving: () => () => 0, beat() {}, again() {} };
  const probe: Probe = { on: false, nodes: new Map(), counted: 0, now: wall, add() {}, count() {} };
  const sheet = { put: (block: ArrayBufferView) => block, take: placed, give() {} } as object as Sheet;
  const sharing = {
    open: () => 0, lend: () => ({}), drop() {}, makeSheet: () => sheet,
    page: (size: number) => ({ file: { bytes: new Uint8Array(size) }, get path() { return leaves.push(this.file.bytes) - 1; } }),
    read: ({ file, at, size }: Omit<Leaf, "file"> & Partial<Leaf>) => file ? file.bytes.slice(at, at + size) : null,
    write: ({ file, at, size }: Leaf, { buffer, byteOffset }: ArrayBufferView) => file.bytes.set(new Uint8Array(buffer, byteOffset, size), at),
  } as object as Sharing;
  function spawn(requests: readonly Registering[]): Spawned {
    const [port, own] = channel(), flag = new Int32Array(1);
    const said = (message: Reply) => {
      own.postMessage(message);
      Atoms.store(flag, 0, 1);
      Atoms.notify(flag, 0);
    };
    let thread: Bench | undefined;
    try {
      threads.push(thread = another(requests));
      thread.ask(["serve", own as object as MessagePort, said]);
    } catch (error) {
      own.onmessage = () => said({ error: explain(error), fatal: true });
    }
    return {
      port: port as object as MessagePort, flag, native: () => false, starved: () => () => 0, take: () => undefined,
      stop() {
        port.close();
        if (!thread) return;
        thread.close();
        threads.splice(threads.indexOf(thread), 1);
      },
    };
  }
  const dispatch = load("nodes")({
    make: { ...Object.fromEntries(parts.map(name => [name, load(name)])), pictures: load("pictures")(2 ** 28) } as Makes,
    core, weaver, lists: load("lists")(weaver, value => core.instruments.numberText(value)), toolkit, toolkitText, watch, serialize: serialize as Given["serialize"], deserialize: deserialize as Given["deserialize"], probe, clocks, sharing, sheet, explain, graphics, Retold, Refused, seconds,
    resolve, denied, disk: { stamp: () => "", look: async () => "" }, defaultHz, programs, office, spawn, recording,
  });
  function ask(...request: Parameters<Dispatch>) {
    try { return dispatch(...request); } finally {
      watch.node = null;
      clocks.leave();
    }
  }
  if (toolkit) ask(["installUi", null, limited]);
  return { ask, threads, leaves, close() { for (const thread of threads.splice(0)) thread.close(); } };
}
