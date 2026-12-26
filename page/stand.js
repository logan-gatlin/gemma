import { Atoms, channel, deserialize, placed, serialize } from "./shims.js";

export function stand({ load, parts, core, clocks, telling: { explain, seconds, Refused, Retold }, wall, toolkit, toolkitText, graphics, programs, office, resolve = path => path, denied, defaultHz, another, recording, weaver = { weave: (names, text) => new Function(...names, text) } }) {
  const threads = [], leaves = [], limited = !!toolkitText;
  const watch = { node: null, finished: 0, moment: undefined, budget: 0, limited: false, limit: run => run(), starved: 0, rested: 0, awaited: null, waits: null, hear() {}, starving: () => () => 0, beat() {}, again() {} };
  const probe = { on: false, nodes: new Map(), counted: 0, now: wall, add() {}, count() {} };
  const sheet = { put: block => block, take: placed, give() {} };
  const sharing = {
    open: () => 0, lend: () => ({}), drop() {}, makeSheet: () => sheet,
    page: size => ({ file: { bytes: new Uint8Array(size) }, get path() { return leaves.push(this.file.bytes) - 1; } }),
    read: ({ file, at, size }) => file ? file.bytes.slice(at, at + size) : null,
    write: ({ file, at, size }, { buffer, byteOffset }) => file.bytes.set(new Uint8Array(buffer, byteOffset, size), at),
  };
  function spawn(requests) {
    const [port, own] = channel(), flag = new Int32Array(1);
    const said = message => {
      own.postMessage(message);
      Atoms.store(flag, 0, 1);
      Atoms.notify(flag, 0);
    };
    let thread;
    try {
      threads.push(thread = another(requests));
      thread.ask(["serve", own, said]);
    } catch (error) {
      own.onmessage = () => said({ error: explain(error), fatal: true });
    }
    return {
      port, flag, native: () => false, starved: () => () => 0, take() {},
      stop() {
        port.close();
        if (!thread) return;
        thread.close();
        threads.splice(threads.indexOf(thread), 1);
      },
    };
  }
  const dispatch = load("nodes")({
    make: { ...Object.fromEntries(parts.map(name => [name, load(name)])), pictures: load("pictures")(2 ** 28) },
    core, weaver, lists: load("lists")(weaver, value => core.instruments.numberText(value)), toolkit, toolkitText, watch, serialize, deserialize, probe, clocks, sharing, sheet, explain, graphics, Retold, Refused, seconds,
    resolve, denied, disk: { stamp: () => "", look: async () => "" }, defaultHz, programs, office, spawn, recording,
  });
  function ask(...request) {
    try { return dispatch(...request); } finally {
      watch.node = null;
      clocks.leave();
    }
  }
  if (toolkit) ask(["installUi", null, limited]);
  return { ask, threads, leaves, close() { for (const thread of threads.splice(0)) thread.close(); } };
}
