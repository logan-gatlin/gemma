const { abs, atan2, ceil, floor, log2, max, min, round, sqrt } = Math;
const bits = 22;

const area = (ax, ay, bx, by, cx, cy) => (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);

export function region(rings) {
  const largest = max(0, ...rings.map(ring => ring.reduce((most, { x, y }) => max(most, abs(x), abs(y)), 0)));
  const cell = 2 ** (ceil(log2(largest)) - bits) || 1, xs = [], ys = [], known = new Map();
  const point = (x, y) => {
    const key = (x + 2 ** 23) * 2 ** 24 + y + 2 ** 23, i = known.get(key) ?? xs.length;
    if (i === xs.length) known.set(key, i), xs.push(x), ys.push(y);
    return i;
  };
  const side = (a, b, c) => area(xs[a], ys[a], xs[b], ys[b], xs[c], ys[c]);

  let edges = [];
  rings.forEach((ring, index) => {
    const points = ring.map(({ x, y }) => point(round(x / cell), round(y / cell)));
    points.forEach((from, step) => {
      const to = points[(step + 1) % points.length];
      if (from !== to) edges.push({ from, to, ring: index, step, ends: [from, to] });
    });
  });
  for (let pass = 0; pass < 20 && meet(edges); pass++) {
    const order = xs.map((_, p) => p).sort((a, b) => xs[a] - xs[b]);
    edges = edges.flatMap(edge => {
      const { from, to } = edge, x = xs[from], y = ys[from], dx = xs[to] - x, dy = ys[to] - y;
      const box = boxOf(edge), reach = abs(dx) + abs(dy), stops = [];
      let low = 0, high = order.length;
      while (low < high) {
        const middle = (low + high) >> 1;
        if (xs[order[middle]] < box.left) low = middle + 1;
        else high = middle;
      }
      for (; low < order.length && xs[order[low]] <= box.right; low++) {
        const p = order[low];
        if (p !== from && p !== to && holds(box, p) && 2 * abs(side(from, to, p)) <= reach) stops.push(p);
      }
      if (!stops.length) return [edge];
      const along = p => (xs[p] - x) * dx + (ys[p] - y) * dy;
      stops.sort((a, b) => along(a) - along(b)).push(to);
      return stops.map((to, i) => ({ ...edge, from: i ? stops[i - 1] : from, to }));
    });
  }

  function boxOf({ from, to }) {
    return { left: min(xs[from], xs[to]), right: max(xs[from], xs[to]), bottom: min(ys[from], ys[to]), top: max(ys[from], ys[to]) };
  }
  function holds(box, p) {
    return xs[p] >= box.left && xs[p] <= box.right && ys[p] >= box.bottom && ys[p] <= box.top;
  }
  function meet(edges) {
    const open = [];
    let found = false;
    for (const e of edges.map(edge => ({ ...edge, ...boxOf(edge) })).sort((a, b) => a.left - b.left)) {
      let kept = 0;
      const inside = (box, p) => p !== box.from && p !== box.to && holds(box, p);
      for (const f of open) {
        if (f.right < e.left) continue;
        open[kept++] = f;
        if (f.top < e.bottom || f.bottom > e.top) continue;
        const a = side(f.from, f.to, e.from), b = side(f.from, f.to, e.to), c = side(e.from, e.to, f.from), d = side(e.from, e.to, f.to);
        if (a * b < 0 && c * d < 0) {
          const t = a / (a - b), x = xs[e.from], y = ys[e.from];
          point(round(x + (xs[e.to] - x) * t), round(y + (ys[e.to] - y) * t));
          found = true;
        } else if (!a && inside(f, e.from) || !b && inside(f, e.to) || !c && inside(e, f.from) || !d && inside(e, f.to)) found = true;
      }
      open.length = kept;
      open.push(e);
    }
    return found;
  }

  const lines = new Map();
  for (const edge of edges) {
    const { from, to } = edge, key = min(from, to) * 2 ** 26 + max(from, to), line = lines.get(key);
    if (line) line.count += line.from === from ? 1 : -1;
    else lines.set(key, { ...edge, count: 1 });
  }
  const web = [...lines.values()].filter(line => line.count), at = xs.map(() => []);
  for (const line of web) at[line.from].push(line), at[line.to].push(line);

  function winding(line) {
    const px = xs[line.from] + xs[line.to], py = ys[line.from] + ys[line.to];
    let around = 0;
    for (const other of web) {
      const ax = 2 * xs[other.from], ay = 2 * ys[other.from], bx = 2 * xs[other.to], by = 2 * ys[other.to];
      if (ay <= py === by <= py || other === line) continue;
      const turn = area(ax, ay, bx, by, px, py);
      if (by > ay ? turn > 0 : turn < 0) around += by > ay ? other.count : -other.count;
    }
    const rise = ys[line.to] - ys[line.from], left = rise > 0 || !rise && xs[line.to] < xs[line.from];
    return left ? [around + line.count, around] : [around, around - line.count];
  }
  for (const first of web) {
    if (first.around) continue;
    first.around = winding(first);
    const next = [first];
    for (let line; line = next.pop();) for (const p of [line.from, line.to]) {
      const other = at[p].length === 2 && at[p].find(other => other !== line);
      if (!other || other.around) continue;
      other.around = (line.to === p) === (other.from === p) ? line.around : [line.around[1], line.around[0]];
      next.push(other);
    }
  }

  const border = web.filter(({ around: [left, right] }) => !left !== !right).map(({ from, to, ring, step, ends, around }) =>
    around[0] ? { from, to, ring, step, ends, backward: false } : { from: to, to: from, ring, step, ends, backward: true });
  const leaving = xs.map(() => []);
  for (const edge of border) leaving[edge.from].push(edge);
  function next({ from, to }) {
    if (leaving[to].length === 1) return leaving[to][0];
    const angle = p => atan2(ys[p] - ys[to], xs[p] - xs[to]), back = angle(from);
    const turn = edge => (back - angle(edge.to) + 4 * Math.PI) % (2 * Math.PI);
    return leaving[to].reduce((best, edge) => !best || turn(edge) < turn(best) ? edge : best, null);
  }
  const loops = [];
  for (const first of border) {
    if (first.used) continue;
    const loop = [];
    let edge = first;
    for (; edge && !edge.used; edge = next(edge)) edge.used = true, loop.push(edge);
    if (edge === first) loops.push({ edges: loop, area: loop.reduce((sum, { from, to }) => sum + xs[from] * ys[to] - xs[to] * ys[from], 0) });
  }

  const contains = (loop, [first]) => {
    const px = xs[first.from] + xs[first.to], py = ys[first.from] + ys[first.to];
    let inside = false;
    for (const { from, to } of loop.edges) {
      const up = 2 * ys[to] > py;
      if (2 * ys[from] > py !== up && area(2 * xs[from], 2 * ys[from], 2 * xs[to], 2 * ys[to], px, py) > 0 === up) inside = !inside;
    }
    return inside;
  };
  const islands = loops.filter(loop => loop.area > 0).map(loop => ({ area: loop.area, loops: [loop.edges] })), order = new Map();
  loops.filter(loop => loop.area > 0).forEach((loop, i) => order.set(loop, islands[i]));
  for (const { edges, area } of loops) {
    if (area > 0) continue;
    let home = null;
    for (const [loop, island] of order) if ((!home || island.area < home.area) && contains(loop, edges)) home = island;
    home?.loops.push(edges);
  }
  return {
    cell, x: xs.map(n => n * cell), y: ys.map(n => n * cell),
    islands: islands.map(({ loops }) => ({ loops, ...fill(loops, side, xs, ys) })),
  };
}

function fill(loops, side, xs, ys) {
  const link = edges => {
    const nodes = edges.map(edge => ({ p: edge.from, edge }));
    nodes.forEach((node, i) => { node.next = nodes[(i + 1) % nodes.length], node.next.before = node; });
    return nodes;
  };
  const opens = ({ before, p, next }, to) => {
    const a = side(before.p, p, to) > 0, b = side(p, next.p, to) > 0;
    return side(before.p, p, next.p) > 0 ? a && b : a || b;
  };
  const rings = loops.map(link), walls = rings.flat(), nodes = rings[0];
  const first = ring => ring.reduce((best, node) => xs[node.p] < xs[best.p] || xs[node.p] === xs[best.p] && ys[node.p] < ys[best.p] ? node : best);
  const holes = rings.slice(1).map(ring => ({ ring, start: first(ring) }))
    .sort((a, b) => xs[a.start.p] - xs[b.start.p] || ys[a.start.p] - ys[b.start.p]);
  for (const { ring, start } of holes) {
    const clear = (a, b) => walls.every(({ p, next: { p: q } }) => {
      if (p === a || p === b) return q === a || q === b || side(a, b, q) !== 0 || !between(a, b, q);
      if (q === a || q === b) return side(a, b, p) !== 0 || !between(a, b, p);
      return !(side(a, b, p) * side(a, b, q) <= 0 && side(p, q, a) * side(p, q, b) <= 0) || !near(a, b, p, q);
    });
    const starts = ring.filter(node => node.p === start.p);
    let join = null;
    for (const node of nearest(xs[start.p], ys[start.p])) {
      const from = opens(node, start.p) && starts.find(start => opens(start, node.p));
      if (from && clear(node.p, start.p)) {
        join = [node, from];
        break;
      }
    }
    const [node, from] = join ?? [nodes[0], start];
    const other = { ...node }, end = { p: from.p, before: from.before, next: other, twin: node };
    if (other.twin) other.twin.twin = other;
    other.before = end, node.next.before = other, from.before.next = end;
    node.next = from, from.before = node, node.edge = null, node.twin = end;
    nodes.push(...ring, other, end), walls.push(other, end);
  }
  function* nearest(x, y) {
    for (let last = -1, far = -1; ;) {
      let best = -1, least = Infinity;
      for (let i = 0; i < nodes.length; i++) {
        const dx = xs[nodes[i].p] - x, dy = ys[nodes[i].p] - y, away = dx * dx + dy * dy;
        if (dx <= 0 && away < least && (away > far || away === far && i > last)) best = i, least = away;
      }
      if (best < 0) return;
      yield nodes[best];
      last = best, far = least;
    }
  }
  function between(a, b, p) {
    return (xs[p] - xs[a]) * (xs[p] - xs[b]) <= 0 && (ys[p] - ys[a]) * (ys[p] - ys[b]) <= 0;
  }
  function near(a, b, p, q) {
    return max(xs[a], xs[b]) >= min(xs[p], xs[q]) && max(xs[p], xs[q]) >= min(xs[a], xs[b]) &&
      max(ys[a], ys[b]) >= min(ys[p], ys[q]) && max(ys[p], ys[q]) >= min(ys[a], ys[b]);
  }

  const way = [nodes[0]];
  for (let node = nodes[0].next; node !== nodes[0]; node = node.next) way.push(node);

  const [left, right] = [min, max].map(pick => nodes.reduce((x, { p }) => pick(x, xs[p]), xs[nodes[0].p]));
  const triangles = [], columns = [], wide = (right - left) / sqrt(nodes.length) || 1, column = x => floor((x - left) / wide);
  const sticks = ({ before, p, next }) => side(before.p, p, next.p) > 0;
  function note(node) {
    const i = column(xs[node.p]);
    if (sticks(node)) columns[i]?.delete(node);
    else (columns[i] ??= new Set()).add(node);
  }
  nodes.forEach(note);
  const free = ({ before: { p: a }, p: b, next: { p: c } }) => {
    const last = column(max(xs[a], xs[b], xs[c]));
    for (let i = column(min(xs[a], xs[b], xs[c])); i <= last; i++) if (columns[i]) for (const { p } of columns[i])
      if (p !== a && p !== b && p !== c && side(a, b, p) >= 0 && side(b, c, p) >= 0 && side(c, a, p) >= 0) return false;
    return true;
  };
  let node = nodes[0];
  for (let rest = nodes.length, waited = 0; rest > 2;) {
    const stuck = waited > rest;
    if (stuck ? waited > 2 * rest || sticks(node) : sticks(node) && free(node)) {
      const { before, p, next } = node;
      triangles.push(before.p, p, next.p);
      before.next = next, next.before = before;
      columns[column(xs[p])]?.delete(node);
      note(before), note(next);
      node = next.next, rest--, waited = 0;
    } else node = node.next, waited++;
  }
  return { triangles, way };
}
