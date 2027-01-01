import type nodes from "../src/nodes.ts";
import type lists from "../src/lists.ts";
import type factories from "../src/factories.ts";
import type { Dispatch, Given, Probe, Sharing, Telling, Watch } from "../src/types.ts";
import { bytesIn, deserialize, placed, serialize } from "./shims.ts";

export interface Parts { readonly nodes: typeof nodes; readonly lists: typeof lists; readonly factories: typeof factories }
export interface Bench { ask(...request: Parameters<Dispatch>): ReturnType<Dispatch>; close(): Promise<void> }
interface Surroundings extends Pick<Given, "core" | "clocks" | "toolkit" | "toolkitText" | "graphics" | "denied" | "defaultHz" | "recording" | "using" | "addressed">, Partial<Pick<Given, "inputs" | "mute" | "office" | "programs" | "resolve" | "weaver">> {
  stamp?(path: string): string; readonly sound?: Given["make"]["sound"]; readonly telling: Telling; readonly opened?: Given["disk"]["opened"];
  load<K extends keyof Parts>(name: K): Parts[K]; wall(): number;
}

function unavailable(): never {
  throw Object.assign(new Error("A web page can't use the programs of a computer."), { alone: true });
}

export function stand({ load, sound, stamp = () => "", core, clocks, telling, wall, toolkit, toolkitText, graphics, inputs, mute = true, programs = { live: "live", film: "film", save: "save" }, office = unavailable, resolve = path => path, denied, defaultHz, recording, using, addressed, opened, weaver = { weave: <F extends Function>(names: readonly string[], text: string) => new Function(...names, text) as F } }: Surroundings) {
  const leaves: Uint8Array[] = [], limited = !!toolkitText;
  const watch: Watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit: run => run(), starved: 0, rested: 0, awaited: null, waits: null, hear() {}, starving: () => () => 0, beat() {}, again() {} };
  const probe: Probe = { on: false, preview: false, now: () => [wall(), 0, 0], add() {}, background() {}, ran() {}, rest() {} };
  const sharing: Sharing = {
    lend: () => ({ ...placed(0), path: "" }), drop() {},
    page(size) {
      const { file } = placed(size);
      return { file, path: String(leaves.push(bytesIn(file)) - 1) };
    },
    read: ({ file, at, size }) => at + size > bytesIn(file).length ? null : bytesIn(file).slice(at, at + size),
    write: ({ file, at, size }, { buffer, byteOffset }) => bytesIn(file).set(new Uint8Array(buffer, byteOffset, size), at),
  };
  const make = load("factories")(2 ** 28);
  const dispatch = load("nodes")({
    make: sound ? { ...make, sound } : make,
    core, weaver, lists: load("lists")(weaver), toolkit, toolkitText, watch, serialize: serialize as Given["serialize"], deserialize: deserialize as Given["deserialize"], probe, clocks, sharing, sheet: { take: placed, give() {} }, graphics, ...telling,
    resolve, denied, disk: { stamp, look: async path => stamp(path), opened }, defaultHz, inputs, mute, programs, office, calm: true, recording, using, addressed,
  });
  const ask = dispatch;
  if (toolkit) ask(["installUi", null, limited]);
  let closing: Promise<void> | undefined;
  async function stop() {
    try { await ask(["shutdown"]); }
    finally { leaves.length = 0; }
  }
  return { ask, leaves, close: () => closing ??= stop() };
}
