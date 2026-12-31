import type { Angles, Canvas, End, Group, Layout, Lead, Places, Port, Route, Terminals, Wire } from "./engine/view.js";

interface Options { across?: number; down?: number; most?: number; inside?: boolean }
export interface Arrangement {
  places: Places; size: number[]; aside: number; first?: number;
  columns?: { x: number; wide: number; ids: string[] }[];
}
export type Layouts = Record<string, Terminals | Layout>;
type Arrange = (ids: string[], cables: Wire[], sizes: Places, options?: Options) => Arrangement;
type Wires = Record<string, Angles>;
import { el, painter } from "./card.js";

const feeding = (cables: Wire[], id: string) => cables.filter(({ to }) => to.node === id).map(({ from }) => from.node);
function deepness(ids: string[], cables: Wire[]) {
  const depths = new Map<string, number>();
  return function depth(id: string, above: string[] = []): number {
    if (depths.has(id)) return depths.get(id)!;
    const deep = Math.max(-1, ...feeding(cables, id).filter(from => from !== id && !above.includes(from) && ids.includes(from)).map(from => depth(from, [...above, id]))) + 1;
    if (!above.length) depths.set(id, deep);
    return deep;
  };
}

const GRID = 22, GAP = 20;
export function landing(from: number[], size: number[], aim: number[], others: number[][]) {
  const way = aim.map((n, i) => Math.round((n - from[i]) / GRID));
  if (!way[0] && !way[1]) return from;
  const at = (cell: number[]) => cell.map((n, i) => from[i] + (way[i] + n) * GRID);
  const free = (place: number[]) => others.every(([left, top, wide, high]) => place[0] >= left + wide + GAP || place[0] + size[0] + GAP <= left || place[1] >= top + high + GAP || place[1] + size[1] + GAP <= top);
  let best, least = Infinity;
  for (let ring = 0; ring * ring < least; ring++) for (let along = -ring; along <= ring; along++) for (const cell of [[ring, along], [-ring, along], [along, ring], [along, -ring]]) {
    const far = cell[0] ** 2 + cell[1] ** 2;
    if (far < least && free(at(cell))) [best, least] = [at(cell), far];
  }
  return best!;
}

export function arranged(ids: string[], cables: Wire[], sizes: Places, { across = 96, down = 44 }: Options = {}) {
  const depth = deepness(ids, cables), feeds = (id: string) => feeding(cables, id), grown: string[][] = [];
  for (const id of ids) (grown[depth(id)] ??= []).push(id);
  const columns = grown.filter(Boolean);
  const tall = (column: string[]) => column.reduce((sum, id) => sum + sizes[id][1] + down, -down), high = Math.max(...columns.map(tall)), places: Places = {};
  let x = 0;
  for (const column of columns) {
    const mean = (id: string) => {
      const near = feeds(id).filter(from => places[from]).map(from => places[from][1] + sizes[from][1] / 2);
      return near.length ? near.reduce((sum, y) => sum + y, 0) / near.length : high / 2;
    }, order = new Map(column.map(id => [id, mean(id)]));
    if (x) column.sort((a, b) => order.get(a)! - order.get(b)!);
    const wide = Math.max(...column.map(id => sizes[id][0]));
    let y = (high - tall(column)) / 2;
    for (const id of column) {
      places[id] = [Math.round(x + (wide - sizes[id][0]) / 2), Math.round(y)];
      y += sizes[id][1] + down;
    }
    x += wide + across;
  }
  return { places, size: [x - across, high], aside: across / 2 };
}

export const NARROW = { edge: 16, next: 36, roof: 24 };
const MARGIN = 18;
export function stacked(ids: string[], cables: Wire[], sizes: Places, { across = 44, down = 36, most = 760, inside = false }: Options = {}) {
  const depth = deepness(ids, cables), sorted = ids.toSorted((a, b) => depth(a) - depth(b)), tall = (column: string[]) => column.reduce((sum, id) => sum + sizes[id][1] + down, -down);
  const columns: string[][] = [];
  if (tall(sorted) <= most) columns.push(sorted);
  else {
    const area = (id: string) => sizes[id][0] * sizes[id][1], ends = sorted.filter(id => !cables.some(({ from }) => from.node === id)), last = (ends.length ? ends : sorted).at(-1)!;
    const first = sorted.filter(id => id !== last && !depth(id)).sort((a, b) => area(a) - area(b))[0], front = inside ? [] : [first, last].filter(Boolean);
    const high = Math.max(inside ? most : tall(front), ...ids.map(id => sizes[id][1]));
    if (!inside) columns.push(front);
    for (const id of sorted) if (!front.includes(id)) {
      if (columns.length > (inside ? 0 : 1) && tall([...columns.at(-1)!, id]) <= high) columns.at(-1)!.push(id);
      else columns.push([id]);
    }
  }
  const places: Places = {}, widths = columns.map(column => Math.max(...column.map(id => sizes[id][0])));
  let x = 0;
  const told = [];
  for (const [i, column] of columns.entries()) {
    let y = 0;
    told.push({ x, wide: widths[i], ids: column });
    for (const id of column) {
      places[id] = [Math.round(x + (widths[i] - sizes[id][0]) / 2), y];
      y += sizes[id][1] + down;
    }
    x += widths[i] + across;
  }
  return { places, size: [x - across, Math.max(...columns.map(tall))], first: widths[0], columns: told, aside: MARGIN };
}

export function nested(lay: Arrange, ids: string[], cables: Wire[], sizes: Places, groups: Group[] = [], terminals: (group: Group, window: number[]) => Layout) {
  const all = { ...sizes }, inner = new Map<string, (Arrangement & { at: number[] }) | null>(), layouts: Layouts = {}, places: Places = {}, home = new Set(groups.flatMap(({ members }) => members));
  const spread = (own: string[], options?: Options) => {
    for (const id of own) {
      const group = groups.find(group => group.id === id);
      if (group && !inner.has(id)) framed(group);
    }
    return lay(own, cables.filter(({ from, to }) => own.includes(from.node) && own.includes(to.node)), all, options);
  };
  const framed = (group: Group) => {
    const { id, members } = group;
    inner.set(id, null);
    const made = spread(members.filter(id => ids.includes(id) || groups.some(group => group.id === id)), { inside: true }), layout = terminals(group, made.size.map((n, way) => n + 2 * (way ? MARGIN : made.aside)));
    const { size: [wide, high], rails: [left, right], window, inputs, outputs } = layout;
    inner.set(id, { ...made, at: made.size.map((n, way) => window![way] + (window![way + 2] - n) / 2) });
    all[id] = layout.size;
    layouts[id] = layout;
    layouts[id + "/in"] = { size: [left, high], inputs: [], outputs: inputs };
    layouts[id + "/out"] = { size: [right, high], inputs: outputs.map(port => ({ ...port, at: [port.at[0] - wide + right, port.at[1]] })), outputs: [] };
  };
  const top = spread([...ids, ...groups.map(({ id }) => id)].filter(id => !home.has(id)));
  const put = (made: Arrangement, [x, y]: number[]) => {
    for (const [id, [a, b]] of Object.entries(made.places)) {
      places[id] = [x + a, y + b];
      if (!inner.has(id)) continue;
      const layout = layouts[id];
      if (!("rails" in layout)) continue;
      const { at } = inner.get(id)!, { size: [wide], rails: [, right] } = layout;
      places[id + "/in"] = places[id];
      places[id + "/out"] = [x + a + wide - right, y + b];
      put(inner.get(id)!, [x + a + at[0], y + b + at[1]]);
    }
  };
  put(top, [0, 0]);
  return { ...top, places, layouts };
}

export function frame(group: Group, layouts: Layouts, wires: Wires, cap?: Canvas) {
  const paint = painter({ cap });
  const { id } = group, layout = layouts[id];
  if (!("rails" in layout)) throw new Error("Missing frame for " + id);
  const inside = [["/in", "<", ">"], ["/out", ">", "<"]].flatMap(([end, own, other]) => Object.entries(wires[id + end] ?? {}).filter(([port]) => port[0] === own).map(([port, joints]) => [other + port.slice(1), joints]));
  return paint({ layout, plugs: group, facts: layout.facts, wires: wires[id], inside: Object.fromEntries(inside) });
}

export function sockets(places: Places, layouts: Layouts) {
  type Card = { box: number[]; host?: number[] };
  const cards = new Map<string, Card & { scale: number }>(), hidden = new Map<string, Card & { at: number[]; toward?: Port["toward"] }>();
  const key = ({ node, port }: End, input: boolean) => JSON.stringify([node, port, input]);
  function put(id: string, x: number, y: number, scale: number, host?: number[]) {
    const layout = layouts[id];
    if (!layout) return;
    const box = [x, y, layout.size[0] * scale, layout.size[1] * scale];
    cards.set(id, { box, scale, host });
    if (!("mounts" in layout)) return;
    for (const { end, input, at: [a, b] } of layout.hidden ?? []) hidden.set(key(end, input), { box, host, at: [x + a * scale, y + b * scale] });
    for (const child of layout.mounts ?? []) if (!child.hidden) put(child.id, x + child.at[0] * scale, y + child.at[1] * scale, child.scale * scale, host ?? box);
  }
  for (const [id, [x, y]] of Object.entries(places)) put(id, x, y, 1);
  return (end: End, input: boolean) => {
    const card = cards.get(end.node);
    if (!card) return hidden.get(key(end, input));
    const { box, scale, host } = card, port = layouts[end.node][input ? "inputs" : "outputs"].find(({ name }) => name === end.port);
    return port && { box, host, at: port.at.map((n, i) => box[i] + n * scale), toward: port.toward };
  };
}

export function cabled(lead: (given: Lead) => Route, cables: Wire[], places: Places, layouts: Layouts) {
  const wires: Wires = {}, drawn = [], raised = [], socket = sockets(places, layouts);
  for (const [i, { from, to }] of cables.entries()) {
    const a = socket(from, false), b = socket(to, true);
    if (!a || !b) continue;
    const { coats, outlet, plug } = lead({ from: a.at, to: b.at, outlet: a.toward, inlet: b.toward, cards: [a.box, b.box] });
    ((wires[from.node] ??= {})["<" + from.port] ??= []).push(outlet);
    ((wires[to.node] ??= {})[">" + to.port] ??= []).push(plug);
    const cable = el("g", { class: "cable", "data-cable": i }, coats.map(({ d, color, opacity }) => el("path", { d, fill: color, opacity })));
    drawn.push(cable);
    for (const host of new Set([a.host, b.host])) if (host) {
      const [x, y, width, height] = host;
      raised.push(el("svg", { x, y, width, height, viewBox: host.join(" "), overflow: "hidden" }, cable));
    }
  }
  return { wires, cables: drawn, raised };
}
