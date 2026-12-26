import { engine, names, shared as base, words } from "gemma:parts";
import { AsyncLocalStorage, Atoms, Buffer, Bun, channel, makeProcess, realmOf, scopeOf, settled, sources } from "./shims.js";
import { stand } from "./stand.js";
import { weaver } from "./weaver.js";

const VALUE = "Page value ", FACTS = ["Page area", "Pointer", "Preferences", "Scroll"];
const denied = {
  openFilm: "A web page can't play films yet", openLive: "A web page can't show cameras and screens yet",
  openSound: "A web page can't hear sounds yet", listen: "A web page can't hear sounds yet",
};
const refusal = control => / on port \d+$/.test(control) ? "A web page can't open network sockets" : "A web page can't reach devices yet";

class Memory extends ArrayBuffer {}

export function worlds(shared, decode, webgpu) {
  const homes = new Map(), asset = (path, whole) => {
    const [all, home] = /^\/at\/(\d+)\//.exec(path) ?? [];
    return all ? homes.get(Number(home))?.(path.slice(all.length), whole) : shared(path);
  };
  const realm = globalThis, wall = performance.now.bind(performance), builtin = sources({ asset, webgpu }), process = makeProcess(builtin), far = new Map();
  const given = (outer, self, require = builtin) => [outer, self, Memory, Bun, process, Buffer, Atoms, require];
  const { clock, telling } = base(...given(realm, realm)), clocks = clock(AsyncLocalStorage), told = telling({ budget: () => 2000, here: () => "/gemma/" });

  function helped(helpers, url, core) {
    const [mark, begin] = helpers[new URL(url).pathname];
    if (!far.has(mark)) {
      const [near, own] = channel(), scope = scopeOf(own);
      begin(...given(scope, scope, name => name === "@gemma/core" ? core : builtin(name)));
      far.set(mark, near);
    }
    const [near, port] = channel();
    far.get(mark).postMessage({ port });
    return near;
  }

  function instance(hz, kinds, requests, own) {
    const files = sources({ asset: (path, whole) => asset(path, whole) ?? own.asset(path, whole) }), outer = realmOf(), ports = [], { core, ui, ...parts } = engine(...given(outer, outer));
    outer[Symbol.for("gemma.core")] = core;
    outer[Symbol.for("gemma.image")] = decode;
    outer[Symbol.for("gemma.connect")] = url => {
      ports.push(helped(own.parts.helpers, url, core));
      return ports.at(-1);
    };
    let made;
    const packed = () => made ??= own.parts.nodes(...given(outer, outer, name => name === "@gemma/core" ? core : files(name)), ...words.map(name => core[name]));
    const bench = stand({
      load: name => parts[name], parts: names, core, clocks, telling: told, wall, programs: {}, resolve: own.resolve, denied, defaultHz: hz, weaver: weaver(own.parts.weave), toolkit: ui,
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

  let opened = 0;
  return ({ kinds, live: [ids, entries, hz], shown }, given) => {
    const home = ++opened, own = { ...given, resolve: path => {
      const file = path.trim().replace(/^file:\/\//i, "");
      return file.startsWith("/") ? file : `/at/${home}/${file}`;
    } };
    homes.set(home, own.asset);
    const { ask, close } = instance(hz, kinds, Object.keys(kinds).map(kind => ["register", kind, null, kind]), own), hung = { handle: null, ticket: null, lit: false }, now = new Map();
    let ready = false;
    const offer = controls => {
      const news = controls.flatMap(control => now.has(control) ? [[control, now.get(control), null]] : FACTS.includes(control) || control.startsWith(VALUE) ? [] : [[control, null, refusal(control)]]);
      if (news.length) ask(["touch", news]);
    };
    const drive = said => {
      for (const [control, value] of Object.entries(said)) {
        if (control.startsWith(VALUE)) own.drives?.(control.slice(VALUE.length), value);
        else ask(["touch", [[control, null, refusal(control)]]]);
      }
    };
    const hear = ({ controls, fresh }) => {
      own.heard?.(controls);
      offer(fresh);
    };
    ask(["live", ids, entries, hz]);
    return {
      hz,
      close() {
        homes.delete(home);
        close();
      },
      async listen() {
        const controls = JSON.parse(await Promise.race([ask(["listen"]), new Promise(done => setTimeout(done, 100, "[]"))]));
        ready = true;
        hear({ controls, fresh: controls });
      },
      touch(control, value) {
        now.set(control, value);
        if (ready) offer([control]);
      },
      async advance(time, patience) {
        const until = wall() + (patience ?? Infinity);
        for (;;) {
          await settled(patience && 250);
          if (!ready) await this.listen();
          const went = JSON.parse(ask(["advance", time, { limit: 1, observe: true }]));
          if (went.watched) hear(went.watched);
          for (const said of went.driven) drive(said);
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
