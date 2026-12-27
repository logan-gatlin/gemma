import type nodes from "../src/nodes.ts";
import type lists from "../src/lists.ts";
import type factories from "../src/factories.ts";
import type { Dispatch, Given, Probe, Receipt, Registering, Reply, Sharing, Spawned, Telling, Watch } from "../src/types.ts";
import { Atoms, bytesIn, channel as common, deserialize, placed, serialize, type Joined } from "./shims.ts";

export interface Parts { readonly nodes: typeof nodes; readonly lists: typeof lists; readonly factories: typeof factories }
export interface Bench { ask(...request: Parameters<Dispatch>): ReturnType<Dispatch>; close(): void }
interface Surroundings extends Pick<Given, "core" | "clocks" | "toolkit" | "toolkitText" | "graphics" | "denied" | "defaultHz" | "recording" | "using">, Partial<Pick<Given, "inputs" | "mute" | "office" | "programs" | "resolve" | "weaver">> {
  readonly telling: Telling; readonly channel?: Joined["channel"]; readonly opened?: Given["disk"]["opened"];
  load<K extends keyof Parts>(name: K): Parts[K]; wall(): number; another(requests: readonly Registering[]): Bench;
}

function unavailable(): never {
  throw Object.assign(new Error("A web page can't use the programs of a computer."), { alone: true });
}

export function stand({ load, core, clocks, telling, wall, toolkit, toolkitText, graphics, inputs, mute = true, programs = { live: "live", film: "film", save: "save" }, office = unavailable, resolve = path => path, denied, defaultHz, another, recording, using, opened, channel = common, weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F } }: Surroundings) {
  const threads: Bench[] = [], leaves: Uint8Array[] = [], limited = !!toolkitText;
  const watch: Watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit: run => run(), starved: 0, rested: 0, awaited: null, waits: null, rests() {}, hear() {}, starving: () => () => 0, beat() {}, again() {} };
  const probe: Probe = { on: false, nodes: new Map(), counted: 0, now: wall, add() {}, count() {} };
  const sharing: Sharing = {
    lend: () => ({ ...placed(0), path: "" }), drop() {},
    page(size) {
      const { file } = placed(size);
      return { file, path: String(leaves.push(bytesIn(file)) - 1) };
    },
    read: ({ file, at, size }) => at + size > bytesIn(file).length ? null : bytesIn(file).slice(at, at + size),
    write: ({ file, at, size }, { buffer, byteOffset }) => bytesIn(file).set(new Uint8Array(buffer, byteOffset, size), at),
  };
  function spawn(requests: readonly Registering[]): Spawned {
    const [port, own] = channel(), flag = new Int32Array(1);
    const said = (message: Reply) => {
      own.postMessage(message);
      Atoms.store(flag, 0, 1);
      Atoms.notify(flag, 0);
    };
    let thread: Bench | undefined, answer: Receipt | undefined;
    const ask = (data: Reply) => {
      answer = undefined;
      port.onmessage?.({ data });
      return answer ?? {};
    };
    try {
      threads.push(thread = another(requests));
      thread.ask(["serve", own as object as MessagePort, said, inputs && ask]);
    } catch (error) {
      own.onmessage = () => said({ error: telling.explain(error), fatal: true });
    }
    return {
      port: port as object as MessagePort, flag, native: () => false, waits: () => false, starved: () => () => 0, take: () => undefined, tell(message) {
        if (typeof message === "object" && "answer" in message) answer = message.answer as Receipt;
        else port.postMessage(message);
      },
      stop() {
        port.close();
        if (!thread) return;
        thread.close();
        threads.splice(threads.indexOf(thread), 1);
      },
    };
  }
  const dispatch = load("nodes")({
    make: load("factories")(2 ** 28),
    core, weaver, lists: load("lists")(weaver), toolkit, toolkitText, watch, serialize: serialize as Given["serialize"], deserialize: deserialize as Given["deserialize"], probe, clocks, sharing, sheet: { take: placed, give() {} }, graphics, ...telling,
    resolve, denied, disk: { stamp: () => "", look: async () => "", opened }, defaultHz, inputs, mute, programs, office, calm: true, sure: true, spawn, recording, using,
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
