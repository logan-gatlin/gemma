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

  function instance(hz, kinds, requests) {
    const outer = realmOf(), ports = [], { core, ui, ...parts } = engine(...given(outer, outer));
    outer[Symbol.for("gemma.core")] = core;
    outer[Symbol.for("gemma.connect")] = url => {
      ports.push(helped(url));
      return ports.at(-1);
    };
    let made;
    const packed = () => made ??= nodes(...given(outer, outer, name => name === "@gemma/core" ? core : builtin(name)), ...words.map(name => core[name]));
    const bench = stand({
      load: name => parts[name], parts: names, core, clocks, telling: told, wall, programs: {}, defaultHz: hz, weaver: weaver(weave), toolkit: ui,
      graphics: file => packed().graphics[file],
      another: requests => instance(hz, kinds, requests),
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

  return ({ kinds, live: [ids, entries, hz], shown, fit }, size) => {
    const { ask, close } = instance(hz, kinds, Object.keys(kinds).map(kind => ["register", kind, null, kind])), hung = { handle: null, ticket: null };
    function resize(size) {
      const own = face => ({ ...face, config: { ...face.config, size }, locals: { ...face.locals, size } });
      ask(["live", ids, entries.map(entry => size && fit.includes(entry.id) ? { ...entry, interface: own(entry.interface) } : entry), hz]);
    }
    resize(size);
    return {
      hz, close, resize,
      async advance(time, patience) {
        const until = wall() + (patience ?? Infinity);
        for (;;) {
          await settled(patience && 250);
          const went = JSON.parse(ask(["advance", time, { limit: 1 }]));
          if (went.reached || wall() >= until) return went;
        }
      },
      restart: () => ask(["reset"]),
      hang(onto) {
        const done = hung.ticket ? hung.ticket() : true;
        if (done === undefined) return false;
        if (!done) hung.handle = null;
        hung.ticket = null;
        const { handle, ticket } = ask(["hang", ...shown, onto, hung.handle]);
        if (ticket) Object.assign(hung, { handle, ticket });
        return !handle || !!ticket;
      },
      get hung() { return !!hung.handle; },
      get faults() { return JSON.parse(ask(["faults"])); },
    };
  };
}
