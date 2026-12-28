import { watch, type FSWatcher } from "node:fs";
import { lstat, realpath, stat } from "node:fs/promises";
import { networkInterfaces } from "node:os";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { LIMIT, type Binding, type Turn } from "./visitors.ts";

export interface Plate extends Binding { readonly id: number; readonly page: string; readonly folder: boolean; readonly stamp: string }
interface Visitor { readonly id: number; web?: Web; late?: boolean; leaving?: Timer; silent?: Timer }
interface Lobby { readonly name: string; plate: Plate; server?: Bun.Server<Visit>; retry?: Timer; readonly ids: Map<string, number>; readonly visitors: Map<string, Visitor>; last: string; serial: number; unheard: number; readonly waiting: Turn[]; queued: number; lost?: boolean; revision: string; watcher?: FSWatcher; refresh?: Timer }
interface Visit { readonly lobby: Lobby; readonly key: string; readonly revision?: string }
type Web = Bun.ServerWebSocket<Visit>;

const MESSAGE = 16_384, MOST = 500, KNOWN = 10_000, LINGER = 3000, SILENT = 8, SLOW = 1 << 20, AGAIN = 1000, REPLACED = 4000, LEFT = 4001;
const lobbies = new Map<string, Lobby>();
let port: MessagePort, bell: Int32Array<SharedArrayBuffer>;

const script = (revision: string) => `(() => {
  const waiting = [], heard = [];
  let web = null, id = null, take = null, pause = 250, key = null, retry, check, warning, note;
  try { if (globalThis.performance?.getEntriesByType?.("navigation")[0]?.type !== "navigate") key = sessionStorage.getItem("gemma"); } catch {}
  if (!key) {
    key = Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, "0")).join("");
    try { sessionStorage.setItem("gemma", key); } catch {}
  }
  const flush = () => { while (take && heard.length) take({ data: heard.shift() }); };
  function paused() {
    if (warning || note || document.hidden) return;
    warning = setTimeout(() => {
      warning = null;
      if (id !== null || document.hidden) return;
      note = document.createElement("div");
      note.setAttribute("role", "status");
      note.textContent = "The project is paused";
      note.style.cssText = "position:fixed;bottom:10%;left:50%;transform:translateX(-50%);z-index:2147483647;pointer-events:none;white-space:nowrap;background:#101719eb;color:white;padding:10px 16px;border-radius:20px;font:16px system-ui";
      (document.body || document.documentElement).append(note);
    }, 1000);
  }
  function stop() {
    const line = web;
    web = id = null;
    clearTimeout(retry);
    clearInterval(check);
    line?.close(${LEFT});
  }
  function call() {
    if (web || document.hidden) return;
    paused();
    const line = web = new WebSocket(location.origin.replace("http", "ws") + "/?" + key + "&${revision}");
    let heardAt = Date.now();
    check = setInterval(() => {
      if (Date.now() - heardAt >= ${SILENT * 1000}) return wake();
      if (line.readyState === 1) line.send("?");
    }, 3000);
    line.onmessage = ({ data }) => {
      if (web !== line) return;
      heardAt = Date.now();
      if (data === "!") return;
      const said = JSON.parse(data);
      if (said.anew) { stop(); return location.reload(); }
      if ("id" in said) {
        id = said.id;
        clearTimeout(warning);
        note?.remove();
        warning = note = null;
        pause = 250;
        for (const text of waiting.splice(0)) line.send(text);
      } else {
        if (heard.length === 64) heard.shift();
        heard.push(said.data);
        flush();
      }
    };
    line.onclose = ({ code }) => {
      if (web !== line) return;
      web = id = null;
      clearInterval(check);
      if (code === ${REPLACED}) {
        try { sessionStorage.removeItem("gemma"); } catch {}
        return location.reload();
      }
      paused();
      retry = setTimeout(call, pause * (1 + Math.random()));
      pause = Math.min(2 * pause, 2000);
    };
  }
  function wake() {
    stop();
    call();
  }
  document.addEventListener("visibilitychange", wake);
  addEventListener("pagehide", stop);
  addEventListener("pageshow", event => { if (event.persisted) wake(); });
  addEventListener("online", wake);
  globalThis.gemma = {
    get id() { return id; },
    get onmessage() { return take; },
    set onmessage(next) {
      take = next;
      queueMicrotask(flush);
    },
    send(value) {
      const text = JSON.stringify(value) ?? "null";
      if (web && web.readyState === 1 && id !== null) return web.send(text);
      if (waiting.length === ${LIMIT}) waiting.shift();
      waiting.push(text);
    },
  };
  call();
})();
`;

function say(...news: readonly unknown[]) {
  port.postMessage(news);
  Atomics.add(bell, 0, 1);
  Atomics.notify(bell, 0);
  if (!Atomics.exchange(bell, 1, 1)) globalThis.postMessage(0);
}
function tell(lobby: Lobby, turn: Turn) {
  const { waiting } = lobby;
  if (lobby.unheard < LIMIT * 2) {
    lobby.unheard++;
    say("visitor", lobby.name, lobby.plate.id, turn);
  } else {
    if (turn[1] === "sent" && ++lobby.queued > LIMIT) {
      waiting.splice(waiting.findIndex(([, what]) => what === "sent"), 1);
      --lobby.queued;
      lobby.lost = true;
    }
    waiting.push(turn);
    if (waiting.length >= LIMIT * 2) {
      const present = Array.from(lobby.visitors.values(), ({ id, web }) => [id, !!web]);
      const messages = waiting.filter(([, what]) => what === "sent");
      waiting.splice(0, waiting.length, ...messages, [0, "present", JSON.stringify(present)]);
    }
  }
}

const numberOf = (address: string) => address.split(".").reduce((sum, part) => sum * 256 + Number(part), 0);
const within = (address: number, [base, mask]: readonly [number, number]) => (address & mask) >>> 0 === (base & mask) >>> 0;
const own = (["10.0.0.0/8", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12", "192.168.0.0/16"]).map(net => {
  const [base, bits] = net.split("/");
  return [numberOf(base), -1 << 32 - Number(bits)] as const;
});
const near = new Map<string, boolean>();
function local(from: string) {
  let is = near.get(from);
  if (is === undefined) {
    const address = numberOf(from), nets = Object.values(networkInterfaces()).flatMap(list => list ?? []).filter(({ family }) => family === "IPv4").map(({ address, netmask }) => [numberOf(address), numberOf(netmask)] as const);
    is = [...own, ...nets].some(net => within(address, net));
    if (near.size === KNOWN) near.clear();
    near.set(from, is);
  }
  return is;
}
const named = (host: string) => /^(?:[\d.]+|[^.]+|[^.]+\.local)(?::\d+)?$/i.test(host);

const visible = (part: string) => !!part && !part.startsWith(".") && !/[\\:\0]/.test(part);

async function fileOf({ page, folder }: Plate, inner: string) {
  if (!visible(basename(page)) || !folder && inner) return null;
  try {
    const parts = folder ? decodeURIComponent(inner || "index.html").split("/") : [basename(page)];
    if (!parts.every(visible) || folder && !(await lstat(resolve(page))).isDirectory()) return null;
    const root = await realpath(folder ? page : dirname(page)), path = await realpath(join(root, ...parts));
    const inside = relative(root, path);
    if (isAbsolute(inside) || !inside.split(sep).every(visible) || !(await stat(path)).isFile()) return null;
    return Bun.file(path);
  } catch {
    return null;
  }
}

const no = (status: number) => new Response(null, { status });
const plain = { "cache-control": "no-cache", "x-content-type-options": "nosniff", "referrer-policy": "no-referrer" };

async function answer(lobby: Lobby, request: Request, server: Bun.Server<Visit>) {
  const from = server.requestIP(request)?.address.replace(/^::ffff:/, "") ?? "", { headers } = request, host = headers.get("host") ?? "";
  if (request.method !== "GET" || !local(from) || !named(host)) return no(404);
  const { pathname, search } = new URL(request.url), inner = pathname.slice(1);
  if (headers.get("upgrade")?.toLowerCase() === "websocket") {
    const origin = headers.get("origin"), [key, revision] = search.slice(1).split("&"), { visitors } = lobby;
    if (inner || origin && URL.parse(origin)?.host !== host || !/^[\w-]{1,64}$/.test(key)) return no(403);
    if (!visitors.has(key) && visitors.size >= MOST) return no(429);
    return server.upgrade(request, { data: { lobby, key, revision } }) ? undefined : no(400);
  }
  if (inner === "gemma.js") return new Response(script(lobby.revision), { headers: { ...plain, "content-type": "text/javascript;charset=utf-8" } });
  const file = await fileOf(lobby.plate, inner);
  return file ? new Response(file, { headers: plain }) : no(404);
}

function numbered(lobby: Lobby, key: string) {
  const { ids, visitors } = lobby, known = ids.get(key);
  if (known !== undefined) ids.delete(key);
  else if (ids.size >= KNOWN) for (const old of ids.keys()) if (!visitors.has(old)) {
    ids.delete(old);
    break;
  }
  const id = known ?? ++lobby.serial;
  ids.set(key, id);
  return id;
}

const websocket: Bun.WebSocketHandler<Visit> = {
  maxPayloadLength: MESSAGE, idleTimeout: SILENT, sendPings: true, perMessageDeflate: false, backpressureLimit: 16 * SLOW, closeOnBackpressureLimit: true,
  open(web) {
    const { lobby, key } = web.data, { visitors } = lobby, old = visitors.get(key);
    if (lobbies.get(lobby.name) !== lobby || !old && visitors.size >= MOST) return web.close(LEFT);
    if (web.data.revision && web.data.revision !== lobby.revision) {
      web.send('{"anew":true}');
      return web.close(LEFT);
    }
    clearTimeout(old?.leaving);
    clearTimeout(old?.silent);
    const visitor: Visitor = { id: numbered(lobby, key), web, silent: setTimeout(() => web.close(LEFT), SILENT * 1000) };
    visitors.set(key, visitor);
    old?.web?.close(REPLACED);
    tell(lobby, [visitor.id, "came"]);
    web.send(JSON.stringify({ id: visitor.id }));
    if (lobby.last) web.send(lobby.last);
  },
  message(web, text) {
    if (typeof text !== "string") return web.close(1007);
    const { lobby, key } = web.data, visitor = lobby.visitors.get(key);
    if (visitor?.web !== web) return;
    if (text === "?") {
      visitor.silent?.refresh();
      web.send("!");
      return;
    }
    if (web.data.revision && web.data.revision !== lobby.revision) return;
    try { JSON.parse(text); } catch { return; }
    visitor.silent?.refresh();
    tell(lobby, [visitor.id, "sent", text]);
  },
  drain(web) {
    const { lobby, key } = web.data, visitor = lobby.visitors.get(key);
    if (visitor?.web !== web || !visitor.late) return;
    visitor.late = false;
    if (lobby.last) web.send(lobby.last);
  },
  close(web) {
    const { lobby, key } = web.data, { visitors } = lobby, visitor = visitors.get(key);
    if (visitor?.web !== web) return;
    clearTimeout(visitor.silent);
    visitor.web = undefined;
    tell(lobby, [visitor.id, "away"]);
    visitor.leaving = setTimeout(() => {
      if (visitors.get(key) !== visitor) return;
      visitors.delete(key);
      tell(lobby, [visitor.id, "went"]);
    }, LINGER);
  },
};

function broadcast({ visitors }: Lobby, text: string) {
  for (const visitor of visitors.values()) if (visitor.web) {
    if (visitor.web.getBufferedAmount() < SLOW) visitor.web.send(text);
    else visitor.late = true;
  }
}

function changed(lobby: Lobby) {
  lobby.revision = crypto.randomUUID();
  broadcast(lobby, '{"anew":true}');
}

function follow(lobby: Lobby) {
  lobby.watcher?.close();
  clearTimeout(lobby.refresh);
  if (!lobby.plate.folder) return;
  try {
    lobby.watcher = watch(lobby.plate.page, { recursive: true }, () => {
      clearTimeout(lobby.refresh);
      lobby.refresh = setTimeout(() => changed(lobby), 100);
    });
    lobby.watcher.on("error", () => lobby.watcher?.close());
  } catch {}
}

function shut({ visitors, server, retry, watcher, refresh }: Lobby) {
  watcher?.close();
  clearTimeout(refresh);
  clearTimeout(retry);
  server?.stop(true);
  for (const [key, { web, leaving, silent }] of visitors) {
    clearTimeout(silent);
    visitors.delete(key);
    clearTimeout(leaving);
    web?.close(1001);
  }
}

function listen(lobby: Lobby) {
  const { name, plate: { id, host, port } } = lobby;
  try {
    lobby.server = Bun.serve<Visit>({
      hostname: host ?? "0.0.0.0", port, reusePort: false, maxRequestBodySize: 0, idleTimeout: 10, development: false,
      fetch: (request, server) => answer(lobby, request, server), websocket, error: () => no(404),
    });
    follow(lobby);
    say("door", name, id, true);
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code;
    const trouble = code === "EADDRNOTAVAIL" ? `This computer has no address ${host}` : code === "EACCES" ? `No permission to use port ${port}` : `Port ${port} is in use`;
    say("door", name, id, false, trouble);
    lobby.retry = setTimeout(() => listen(lobby), AGAIN);
  }
}

const orders = {
  open(plates: ReadonlyMap<string, Plate>) {
    for (const [name, lobby] of lobbies) if (plates.get(name)?.id !== lobby.plate.id) {
      lobbies.delete(name);
      shut(lobby);
    }
    for (const [name, plate] of plates) {
      const lobby = lobbies.get(name);
      if (lobby) {
        const anew = plate.page !== lobby.plate.page || plate.stamp !== lobby.plate.stamp;
        lobby.plate = plate;
        if (anew) { follow(lobby); changed(lobby); }
      } else {
        const created: Lobby = { name, plate, ids: new Map(), visitors: new Map(), serial: 0, unheard: 0, waiting: [], queued: 0, revision: crypto.randomUUID(), last: "" };
        lobbies.set(name, created);
        listen(created);
      }
    }
  },
  tell(name: string, text: string, id?: number) {
    const lobby = lobbies.get(name), said = `{"data":${text}}`;
    if (!lobby) return;
    if (id !== undefined) {
      const web = lobby.visitors.values().find(visitor => visitor.id === id)?.web;
      if (web && web.getBufferedAmount() < SLOW) web.send(said);
      return;
    }
    lobby.last = said;
    broadcast(lobby, said);
  },
  heard(name: string, id: number, count: number) {
    const lobby = lobbies.get(name);
    if (lobby?.plate.id !== id) return;
    lobby.unheard -= count;
    if (lobby.lost) { tell(lobby, [0, "lost"]); lobby.lost = false; }
    for (const turn of lobby.waiting.splice(0, LIMIT * 2 - lobby.unheard)) {
      if (turn[1] === "sent") --lobby.queued;
      tell(lobby, turn);
    }
  },
};

addEventListener("message", ({ data }: MessageEvent<{ readonly port: MessagePort; readonly bell: Int32Array<SharedArrayBuffer> }>) => {
  ({ port, bell } = data);
  port.onmessage = ({ data: [order, ...words] }: { readonly data: readonly [order: keyof typeof orders, ...words: unknown[]] }) => Reflect.apply(orders[order], orders, words);
}, { once: true });
