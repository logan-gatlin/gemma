import type { Door, Table, Transform } from "@gemma/core";
import { isColumn } from "@gemma/graphics/pass.ts";
import type { Surfaced } from "./surface.ts";

export interface Level { readonly index: Uint32Array; readonly count: number; readonly error: number }
export type Made = { readonly columns: Plain["columns"]; readonly levels: readonly Level[] } | null;
export type Surface = Surfaced & { readonly levels?: readonly Level[] };
export interface Plain { readonly count: number; readonly columns: Table<Float32Array | null> & { readonly position: Float32Array } }
interface Entry { readonly made: Surface; plain: Plain | null }
export interface Order { readonly id?: number; readonly surface: Plain; readonly cells?: Int32Array; readonly answer?: MessagePort }
type Desk = Door<Order, { readonly id: number; readonly made: Made }>;
interface Media { readonly card: { readonly patient: boolean; wait(cells: Int32Array, cell: number, old: number): number } }
const { card }: Media = Reflect.get(globalThis, Symbol.for("gemma.media")), connect: (url: URL) => Desk & { unref?(): void } = Reflect.get(globalThis, Symbol.for("gemma.connect"));
const { hypot, max } = Math, most = 3_000_000, crowd = 8, unseen = 0.3, known = new WeakMap<Surfaced, Entry>(), waiting = new Map<number, Entry>();
let port: ReturnType<typeof connect> | undefined, serial = 0;

function open() {
  const own = connect(new URL("./simplify-worker.ts", import.meta.url));
  own.onmessage = ({ data: { id, made } }) => {
    Object.assign(waiting.get(id)?.made ?? {}, made);
    waiting.delete(id);
  };
  own.unref?.();
  own.addEventListener("close", () => {
    if (port === own) port = undefined;
    waiting.clear();
  });
  return port = own;
}

function atOnce(desk: Desk, surface: Order["surface"]): Made | undefined {
  const { port1, port2 } = new MessageChannel(), cells = new Int32Array(new SharedArrayBuffer(4));
  desk.postMessage({ surface, cells, answer: port2 }, [port2]);
  card.wait(cells, 0, 0);
  const received = process.getBuiltinModule("node:worker_threads").receiveMessageOnPort(port1);
  port1.close();
  return received?.message.made;
}

const isPlain = (surface: Surfaced): surface is Surfaced & Plain => !Object.values(surface.columns).some(data => isColumn(data));
function ask({ count, columns }: Plain, entry: Entry) {
  if (waiting.size === crowd) return;
  entry.plain = null;
  const desk = port ?? open();
  if (card.patient) return Object.assign(entry.made, atOnce(desk, { count, columns }));
  waiting.set(++serial, entry);
  desk.postMessage({ id: serial, surface: { count, columns } });
}

export function simplified(surface: Surfaced): Surface {
  const entry = known.get(surface);
  if (!entry) known.set(surface, { made: { ...surface }, plain: surface.count <= most && isPlain(surface) ? surface : null });
  else if (entry.plain) ask(entry.plain, entry);
  return entry?.made ?? surface;
}

export const longestOf = ({ x, y, z }: Transform) => max(hypot(...x), hypot(...y), z ? hypot(...z) : 1);
export function levelFor({ levels, longest }: { readonly levels: readonly Level[]; readonly longest: number }, point: number) {
  const allowed = unseen * point / longest;
  return levels.findLastIndex(({ error }) => error <= allowed);
}
