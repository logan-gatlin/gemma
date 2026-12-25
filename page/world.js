import { engine, helpers, names, nodes, shared, words } from "gemma:parts";
import { AsyncLocalStorage, Atoms, Buffer, Bun, channel, makeProcess, realmOf, scopeOf, settled, sources } from "./shims.js";
import { stand } from "./stand.js";
import { weaver } from "./weaver.js";

class Memory extends ArrayBuffer {}

export function worlds(asset, weave) {
  const realm = globalThis, wall = performance.now.bind(performance), builtin = sources({ asset }), process = makeProcess(builtin), far = new Map();
  const given = (outer, self, require = builtin) => [outer, self, Memory, Bun, process, Buffer, Atoms, require];
  const { clock, telling } = shared(...given(realm, realm)), clocks = clock(AsyncLocalStorage), told = telling({ budget: () => 2000, here: () => "/gemma/" });

  function helped(url) {
    const place = new URL(url).pathname;
    if (!far.has(place)) {
      const [near, own] = channel(), scope = scopeOf(own);
      helpers[place](...given(scope, scope));
      far.set(place, near);
    }
    const [near, port] = channel();
    far.get(place).postMessage({ port });
    return near;
  }

  function instance(hz, kinds, requests, own) {
    const files = sources({ asset: path => own.asset(path) ?? asset(path) }), outer = realmOf(), ports = [], { core, ui, ...parts } = engine(...given(outer, outer));
    outer[Symbol.for("gemma.core")] = core;
    outer[Symbol.for("gemma.connect")] = url => {
      ports.push(helped(url));
      return ports.at(-1);
    };
    let made;
    const packed = () => made ??= nodes(...given(outer, outer, name => name === "@gemma/core" ? core : files(name)), ...words.map(name => core[name]));
    const bench = stand({
      load: name => parts[name], parts: names, core, clocks, telling: told, wall, programs: {}, defaultHz: hz, weaver: weaver(weave), toolkit: ui,
      graphics: file => packed().graphics[file],
      another: requests => instance(hz, kinds, requests, own),
      recording: id => own.recorded[id] ?? null,
    });
    function ask(request) {
      if (request[0] !== "register") return bench.ask(request);
      bench.ask(["clearDefinition"]);
      return bench.ask(request, { default: packed().kinds[kinds[request[1]]] });
    }
    for (const request of requests) ask(request);
    return {
      ask,
      close() {
        bench.close();
        for (const port of ports) port.close();
      },
    };
  }

  return ({ kinds, live: [ids, entries, hz], shown }, own) => {
    const { ask, close } = instance(hz, kinds, Object.keys(kinds).map(kind => ["register", kind, null, kind]), own), hung = { handle: null, ticket: null, lit: false }, given = new Map();
    let ready = false;
    const offer = (controls = []) => {
      const news = controls.filter(control => given.has(control)).map(control => [control, given.get(control), null]);
      if (news.length) ask(["touch", news]);
    };
    ask(["live", ids, entries, hz]);
    return {
      hz, close,
      async listen() {
        const controls = JSON.parse(await Promise.race([ask(["listen"]), new Promise(done => setTimeout(done, 100, "[]"))]));
        offer(controls);
        ready = true;
        return controls;
      },
      touch(control, value) {
        given.set(control, value);
        if (ready) offer([control]);
      },
      async advance(time, patience) {
        const until = wall() + (patience ?? Infinity);
        for (;;) {
          await settled(patience && 250);
          if (!ready) await this.listen();
          const went = JSON.parse(ask(["advance", time, { limit: 1, observe: true }]));
          offer(went.watched?.fresh);
          if (went.reached || wall() >= until) return went;
        }
      },
      restart() {
        ready = false;
        ask(["reset"]);
      },
      hang(onto) {
        const done = hung.ticket ? hung.ticket() : true;
        if (done === undefined) return false;
        if (hung.ticket) hung.lit = done;
        if (!done) hung.handle = null;
        hung.ticket = null;
        const { handle, ticket } = ask(["hang", ...shown, onto, hung.handle]);
        if (ticket) Object.assign(hung, { handle, ticket });
        return !handle;
      },
      dim() { Object.assign(hung, { handle: null, ticket: null, lit: false }); },
      rest() { ask(["rest"]); },
      get lit() { return hung.lit; },
      get held() { return ask(["held"]); },
      get faults() { return JSON.parse(ask(["faults"])); },
    };
  };
}
