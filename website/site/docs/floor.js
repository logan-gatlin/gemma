import { el, plug } from "./card.js";

const feeding = (cables, id) => cables.filter(({ to }) => to.node === id).map(({ from }) => from.node);
function deepness(ids, cables) {
  const depths = new Map();
  return function depth(id, above = []) {
    if (depths.has(id)) return depths.get(id);
    const deep = Math.max(-1, ...feeding(cables, id).filter(from => from !== id && !above.includes(from) && ids.includes(from)).map(from => depth(from, [...above, id]))) + 1;
    if (!above.length) depths.set(id, deep);
    return deep;
  };
}

export function arranged(ids, cables, sizes, { across = 96, down = 44 } = {}) {
  const depth = deepness(ids, cables), feeds = id => feeding(cables, id), grown = [];
  for (const id of ids) (grown[depth(id)] ??= []).push(id);
  const columns = grown.filter(Boolean);
  const tall = column => column.reduce((sum, id) => sum + sizes[id][1] + down, -down), high = Math.max(...columns.map(tall)), places = {};
  let x = 0;
  for (const column of columns) {
    const mean = id => {
      const near = feeds(id).filter(from => places[from]).map(from => places[from][1] + sizes[from][1] / 2);
      return near.length ? near.reduce((sum, y) => sum + y, 0) / near.length : high / 2;
    }, order = new Map(column.map(id => [id, mean(id)]));
    if (x) column.sort((a, b) => order.get(a) - order.get(b));
    const wide = Math.max(...column.map(id => sizes[id][0]));
    let y = (high - tall(column)) / 2;
    for (const id of column) {
      places[id] = [Math.round(x + (wide - sizes[id][0]) / 2), Math.round(y)];
      y += sizes[id][1] + down;
    }
    x += wide + across;
  }
  return { places, size: [x - across, high] };
}

export const NARROW = { edge: 16, next: 36, roof: 24 };
export function stacked(ids, cables, sizes, { across = 44, down = 36, most = 760, inside = false } = {}) {
  const depth = deepness(ids, cables), sorted = ids.toSorted((a, b) => depth(a) - depth(b)), tall = column => column.reduce((sum, id) => sum + sizes[id][1] + down, -down);
  const columns = [];
  if (tall(sorted) <= most) columns.push(sorted);
  else {
    const area = id => sizes[id][0] * sizes[id][1], ends = sorted.filter(id => !cables.some(({ from }) => from.node === id)), last = (ends.length ? ends : sorted).at(-1);
    const first = sorted.filter(id => id !== last && !depth(id)).sort((a, b) => area(a) - area(b))[0], front = inside ? [] : [first, last].filter(Boolean);
    const high = Math.max(inside ? most : tall(front), ...ids.map(id => sizes[id][1]));
    if (!inside) columns.push(front);
    for (const id of sorted) if (!front.includes(id)) {
      if (columns.length > (inside ? 0 : 1) && tall([...columns.at(-1), id]) <= high) columns.at(-1).push(id);
      else columns.push([id]);
    }
  }
  const places = {}, widths = columns.map(column => Math.max(...column.map(id => sizes[id][0])));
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
  return { places, size: [x - across, Math.max(...columns.map(tall))], first: widths[0], columns: told };
}

const RAIL = 46, ROOM = { roof: 62, foot: 26, side: 26, step: 54 };
export function nested(lay, ids, cables, sizes, groups = []) {
  const all = { ...sizes }, inner = new Map(), layouts = {}, places = {}, home = new Set(groups.flatMap(({ members }) => members));
  const spread = (own, options) => {
    for (const id of own) {
      const group = groups.find(group => group.id === id);
      if (group && !inner.has(id)) framed(group);
    }
    return lay(own, cables.filter(({ from, to }) => own.includes(from.node) && own.includes(to.node)), all, options);
  };
  const framed = ({ id, members, inputs = [], outputs = [] }) => {
    inner.set(id, null);
    const made = spread(members.filter(id => ids.includes(id) || groups.some(group => group.id === id)), { inside: true }), high = Math.max(made.size[1], ROOM.step * (Math.max(inputs.length, outputs.length) - 1)) + ROOM.roof + ROOM.foot, wide = made.size[0] + 2 * (RAIL + ROOM.side);
    const row = side => (name, i) => ({ name, at: [side, ROOM.roof + 20 + ROOM.step * i] });
    inner.set(id, made);
    all[id] = [wide, high];
    layouts[id] = { size: all[id], inputs: inputs.map(row(RAIL / 2)), outputs: outputs.map(row(wide - RAIL / 2)) };
    layouts[id + "/in"] = { size: [RAIL, high], inputs: [], outputs: inputs.map(row(RAIL / 2)) };
    layouts[id + "/out"] = { size: [RAIL, high], inputs: outputs.map(row(RAIL / 2)), outputs: [] };
  };
  const top = spread([...ids, ...groups.map(({ id }) => id)].filter(id => !home.has(id)));
  const put = (made, [x, y]) => {
    for (const [id, [a, b]] of Object.entries(made.places)) {
      places[id] = [x + a, y + b];
      if (!inner.has(id)) continue;
      places[id + "/in"] = places[id];
      places[id + "/out"] = [x + a + all[id][0] - RAIL, y + b];
      put(inner.get(id), [x + a + RAIL + ROOM.side, y + b + ROOM.roof]);
    }
  };
  put(top, [0, 0]);
  return { ...top, places, layouts };
}

export function frame({ name, id }, cables, layouts, wires) {
  const { inputs, outputs } = layouts[id], role = port => {
    const { to } = cables.find(({ from }) => from.node === id + "/in" && from.port === port) ?? {};
    return layouts[to?.node]?.inputs.find(({ name }) => name === to.port)?.role ?? "override";
  };
  const rail = (ports, input) => ports.length > 0 && el("div", { class: input ? "node rail" : "node rail last" }, [0, 1, 2].map(() => el("i", { class: "plate" })), ports.map(({ name, at }) => {
    const [outer, inner] = [wires[id]?.[(input ? ">" : "<") + name], wires[id + (input ? "/in" : "/out")]?.[(input ? "<" : ">") + name]];
    return [el("span", { class: "jack", "data-port": name, "data-side": input ? "input" : "output", "data-role": input ? role(name) : "output", style: `left:${RAIL / 2}px;top:${at[1]}px` }, outer && plug(input, outer), inner && plug(!input, inner)), el("span", { class: "legend", style: `left:0;width:${RAIL}px;top:${at[1] + 16}px` }, name)];
  }));
  return el("div", { class: "border" }, el("strong", null, name), rail(inputs, true), rail(outputs));
}

export function cabled(lead, cables, places, layouts) {
  const wires = {}, drawn = [];
  for (const [i, { from, to }] of cables.entries()) {
    const spot = (end, side) => {
      const port = layouts[end.node]?.[side].find(({ name }) => name === end.port), [x, y] = places[end.node] ?? [];
      return port && [x + port.at[0], y + port.at[1]];
    };
    const ends = [spot(from, "outputs"), spot(to, "inputs")];
    if (!ends[0] || !ends[1]) continue;
    const box = ({ node }) => [...places[node], ...layouts[node].size], { coats, outlet, plug } = lead({ from: ends[0], to: ends[1], cards: [box(from), box(to)] });
    ((wires[from.node] ??= {})["<" + from.port] ??= []).push(outlet);
    ((wires[to.node] ??= {})[">" + to.port] ??= []).push(plug);
    drawn.push(el("g", { class: "cable", "data-cable": i }, coats.map(({ d, color, opacity }) => el("path", { d, fill: color, opacity }))));
  }
  return { wires, cables: drawn };
}
