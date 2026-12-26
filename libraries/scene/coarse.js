const { card } = globalThis[Symbol.for("gemma.media")], connect = globalThis[Symbol.for("gemma.connect")];
const { hypot, max } = Math, most = 3_000_000, crowd = 8, unseen = 0.3, known = new WeakMap(), waiting = new Map();
let port, serial = 0;

function open() {
  const own = port = connect(new URL("./simplify-worker.js", import.meta.url));
  own.onmessage = ({ data: { id, made } }) => {
    Object.assign(waiting.get(id)?.made ?? {}, made);
    waiting.delete(id);
  };
  own.unref?.();
  own.addEventListener("close", () => {
    if (port === own) port = undefined;
    waiting.clear();
  });
}

function atOnce(surface) {
  const { port1, port2 } = new MessageChannel(), cells = new Int32Array(new SharedArrayBuffer(4));
  port.postMessage({ surface, cells, answer: port2 }, [port2]);
  card.wait(cells, 0, 0);
  const { message } = process.getBuiltinModule("node:worker_threads").receiveMessageOnPort(port1);
  port1.close();
  return message.made;
}

function ask({ count, columns }, entry) {
  if (waiting.size === crowd) return;
  entry.asked = true;
  if (!port) open();
  if (card.patient) return Object.assign(entry.made, atOnce({ count, columns }));
  waiting.set(++serial, entry);
  port.postMessage({ id: serial, surface: { count, columns } });
}

export function simplified(surface) {
  const entry = known.get(surface);
  if (!entry) known.set(surface, { made: { ...surface }, asked: surface.count > most || Object.values(surface.columns).some(data => data?.desk) });
  else if (!entry.asked) ask(surface, entry);
  return entry?.made ?? surface;
}

export const longestOf = ({ x, y, z }) => max(hypot(...x), hypot(...y), z ? hypot(...z) : 1);
export function levelFor({ levels, longest }, point) {
  const allowed = unseen * point / longest;
  return levels.findLastIndex(({ error }) => error <= allowed);
}
