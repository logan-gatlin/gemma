import type { Section } from "./section.ts";

export interface Ray { readonly x: number; readonly y: number; dx: number; dy: number; radius: number }
interface Edge { readonly point: number; readonly length: number; readonly u: number; readonly v: number }
interface Strip { readonly a: Ray; readonly b: Ray; readonly length: number; readonly start: number; readonly end: number }
const { abs, cos, fround, hypot, max, min, PI, sin } = Math;
const room = 0.999;

function apart({ a, b }: Strip, { a: c, b: d }: Strip, limit: number) {
  const ar = min(limit, a.radius), br = min(limit, b.radius), cr = min(limit, c.radius), dr = min(limit, d.radius);
  const ax = a.x + ar * a.dx, ay = a.y + ar * a.dy, bx = b.x + br * b.dx, by = b.y + br * b.dy;
  const cx = c.x + cr * c.dx, cy = c.y + cr * c.dy, dx = d.x + dr * d.dx, dy = d.y + dr * d.dy;
  const outside = (x: number, y: number, u: number, v: number) =>
    u * (c.y - y) < v * (c.x - x) && u * (d.y - y) < v * (d.x - x) && u * (cy - y) < v * (cx - x) && u * (dy - y) < v * (dx - x);
  return outside(a.x, a.y, b.x - a.x, b.y - a.y) || outside(b.x, b.y, b.dx, b.dy)
    || outside(bx, by, ax - bx, ay - by) || outside(a.x, a.y, -a.dx, -a.dy);
}

function trim(strips: Strip[]) {
  const bounds = strips.map(strip => {
    const { a, b } = strip;
    const ax = a.x + a.dx * a.radius, ay = a.y + a.dy * a.radius, bx = b.x + b.dx * b.radius, by = b.y + b.dy * b.radius;
    return { ...strip, left: min(a.x, b.x, ax, bx), right: max(a.x, b.x, ax, bx), low: min(a.y, b.y, ay, by), high: max(a.y, b.y, ay, by) };
  }).sort((a, b) => a.left - b.left);
  for (let i = 0; i < bounds.length; i++) {
    const one = bounds[i];
    for (let j = i + 1; j < bounds.length && bounds[j].left <= one.right; j++) {
      const two = bounds[j];
      if (one.high < two.low || two.high < one.low || one.a === two.b || one.b === two.a) continue;
      if (apart(one, two, Infinity) || apart(two, one, Infinity)) continue;
      const ends = [one.a, one.b, two.a, two.b];
      let low = 0, high = max(...ends.map(ray => ray.radius));
      for (let k = 0; k < 32; k++) {
        const mid = (low + high) / 2;
        if (apart(one, two, mid) || apart(two, one, mid)) low = mid;
        else high = mid;
      }
      for (const end of ends) end.radius = min(end.radius, low * room);
    }
  }
}

function bisector(before: Edge, after: Edge) {
  const dx = -before.v - after.v, dy = before.u + after.u, scale = 2 / (dx * dx + dy * dy);
  return { dx: dx * scale, dy: dy * scale };
}

function spread(edges: Edge[], corners: Ray[], radius: number) {
  const n = edges.length, on = (i: number) => (i + 1) % n;
  const reach = edges.map(({ length, u, v }, i) => {
    const a = corners[i], b = corners[on(i)], left = a.dx * u + a.dy * v, right = b.dx * u + b.dy * v;
    return left > 0 && right < 0 ? length / (left - right) : Infinity;
  });
  const open = reach.flatMap((limit, i) => limit < radius ? [] : [i]);
  open.forEach((start, k) => {
    const end = open[(k + 1) % open.length];
    if (on(start) === end || start === end) return;
    const { dx, dy } = bisector(edges[start], edges[end]);
    if (!(hypot(dx, dy) < 3)) return;
    let stop = radius;
    for (let i = on(start); i !== end; i = on(i)) {
      if (dy * edges[i].u - dx * edges[i].v < 1) return;
      stop = min(stop, reach[i]);
    }
    const share = room * stop / radius;
    for (let i = on(start); i !== on(end); i = on(i)) {
      corners[i].dx = dx + (corners[i].dx - dx) * share;
      corners[i].dy = dy + (corners[i].dy - dy) * share;
    }
  });
  const turns = edges.flatMap(({ u, v }, i) => {
    const before = edges.at(i - 1)!;
    return u * before.u + v * before.v < 1 - 1e-14 ? [i] : [];
  });
  if (turns.length < 2) return;
  turns.forEach((from, k) => {
    const to = turns[(k + 1) % turns.length], a = corners[from], b = corners[to], length = hypot(b.x - a.x, b.y - a.y);
    for (let i = (from + 1) % edges.length; i !== to; i = (i + 1) % edges.length) {
      const ray = corners[i], t = hypot(ray.x - a.x, ray.y - a.y) / length;
      ray.dx = a.dx + (b.dx - a.dx) * t;
      ray.dy = a.dy + (b.dy - a.dy) * t;
    }
  });
}

export const radiusOf = ({ box }: Section, depth: number, bevel: number) => box ? min(bevel, depth / 2, box[2], box[3]) : 0;

export function inset(section: Section, radius: number) {
  const { x, y, caps } = section, rays: Ray[] = [];
  const all: Strip[] = [];
  for (const cap of caps) {
    const strips: Strip[] = [];
    for (const loop of cap.loops) {
      const edges = loop.map(({ from, to }) => {
        const dx = x[to] - x[from], dy = y[to] - y[from], length = hypot(dx, dy);
        return { point: from, u: dx / length, v: dy / length, length };
      });
      const corners = edges.map(({ point }, i) => {
        if (rays[point]) {
          rays[point].radius = 0;
          return rays[point];
        }
        return rays[point] = { x: x[point], y: y[point], ...bisector(edges.at(i - 1)!, edges[i]), radius };
      });
      spread(edges, corners, radius);
      edges.forEach(({ length, u, v }, i) => {
        const a = corners[i], b = corners[(i + 1) % corners.length];
        const start = a.dx * u + a.dy * v, end = b.dx * u + b.dy * v, approach = start - end;
        if (approach > 0) {
          const stop = room * length / approach;
          a.radius = min(a.radius, stop), b.radius = min(b.radius, stop);
        }
        strips.push({ a, b, length, start, end });
      });
    }
    trim(strips);
    for (const strip of strips) all.push(strip);
  }
  for (const order of [all, all.toReversed()]) for (let pass = 0; pass < 2; pass++) {
    for (const { a, b, length, start, end } of order) {
      const small = min(a.radius, b.radius), space = length - small * (start - end), slope = max(1, abs(start), abs(end));
      if (a.radius > small) a.radius = min(a.radius, small + space / (slope + max(0, start)));
      if (b.radius > small) b.radius = min(b.radius, small + space / (slope + max(0, -end)));
    }
  }
  const left = x.map((x, i) => rays[i] ? fround(x + rays[i].radius * rays[i].dx) : x);
  const up = y.map((y, i) => rays[i] ? fround(y + rays[i].radius * rays[i].dy) : y);
  const top = { ...section, x: left, y: up, caps: caps.map(cap => cap.inset(left, up)) };
  return { top, rays };
}

export function profile(steps: number) {
  return Array.from({ length: 2 * steps + 2 }, (_, layer) => {
    const front = layer > steps, i = front ? layer - steps - 1 : steps - layer, side = front ? 1 : -1;
    const share = steps ? i / steps : 0, angle = PI / 2 * share;
    const across = share === 1 ? 0 : cos(angle), rise = sin(angle);
    return { side, across, rise: side * rise, inset: 1 - across, drop: 1 - rise, travel: 1 - share };
  });
}
