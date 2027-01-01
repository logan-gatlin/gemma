import { gp, type Mesh, type Numbers, type Pull, type Handler, type Transform, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { clamp, memo, rangeOf, typeOf, vectors } from "@gemma/core/internal.ts";
import { bounds, flatten, markup } from "@gemma/graphics";
import { canvas, moved, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { gathered, repaint, type Drawing } from "@gemma/graphics/drawing.ts";
import { about } from "@gemma/graphics/pass.ts";
import { along, distance, inverse, plan, type Faces, type Pieces } from "./attachment.ts";
import { cut } from "./clipping.ts";
import { globeOf, surfacePoints } from "./surface.ts";
import { allOf } from "./moved.ts";
import { axisGlow, behind, orbit, shade, spin, type Orbit } from "./orbit.ts";
import type { Contour, Knot, Matrix } from "@gemma/graphics/knots.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Node = Vector3 | null;
interface Flat { readonly flat: (u: number, v: number) => Vector3; readonly nodes?: undefined }
interface Bent { readonly nodes: readonly (readonly Node[])[]; readonly flat?: undefined }
interface Shown { readonly id: number; readonly i: number; readonly size: Vector2; readonly shape: Flat | Bent; readonly points: readonly Vector3[] }
type Scene = ReturnType<typeof stage>;
interface Corner { readonly uv: Vector2; readonly at: Vector3 }
type Corners = readonly [Corner, Corner, Corner];
interface Struck { readonly away: number; readonly depth: number; readonly id: number; readonly size: Vector2; readonly uv: Vector2 }
interface Solid {
  readonly mesh?: Mesh; readonly height: number; readonly chosen?: number; readonly pieces?: Pieces | null; readonly placed?: Transform<3> | null;
  readonly preview: boolean; readonly face?: number | null; readonly across?: number | null; readonly up?: number | null; readonly rotation?: number;
}
const { abs, atan2, ceil, floor, hypot, max, min, PI, round } = Math, { cross, dot, minus, mix, plus, times } = vectors;
const degree = PI / 180, arm = 40;
export const width = 300;

export function mark(outline: readonly Numbers[]) {
  const corners = outline.map(([x, y]): Vector2 => [x, y]), middle = times(corners.reduce((sum, p) => plus(sum, p)), 1 / corners.length);
  const clear = (p: Vector2) => corners.every((from, i) => {
    const way = minus(corners[(i || corners.length) - 1], from), long = dot(way, way), on = long ? dot(minus(p, from), way) / long : 0;
    return distance(p, plus(from, way, clamp(on))) >= 7.5;
  });
  return Array.from({ length: 41 }, (_, i) => mix(corners[0], middle, i / 40)).find(clear);
}

const shapes = memo((mesh: Mesh) => {
  if (globeOf(mesh)) {
    const steps = 32, find = surfacePoints(mesh), ticks = Array.from({ length: steps + 1 }, (_, i) => i / steps);
    return new Map<number, Bent>([[0, { nodes: ticks.map(u => ticks.map(v => find(0, u, v)?.position ?? null)) }]]);
  }
  const steps = 12, [position, uv, face] = allOf(mesh, ["position", "uv", "face"]), triangles = new Map<number, number[]>();
  for (let i = 0; i < face.length; i += 3) {
    let own = triangles.get(face[i]);
    if (!own) triangles.set(face[i], own = []);
    own.push(i);
  }
  const shares = (i: number) => {
    const [u, v, u1, v1, u2, v2] = uv.subarray(2 * i, 2 * i + 6), [a, b, c, d] = [u1 - u, v1 - v, u2 - u, v2 - v], area = a * d - b * c;
    if (!area) return [];
    return [{ i, area: abs(area), box: [u, v, u1, v1, u2, v2], at: (s: number, t: number): Vector3 => {
      const one = ((s - u) * d - c * (t - v)) / area, two = (a * (t - v) - (s - u) * b) / area;
      return [1 - one - two, one, two];
    } }];
  };
  const weigh = (i: number, parts: Vector3) => three(k => parts.reduce((sum, part, j) => sum + part * position[3 * (i + j) + k], 0));
  return new Map(Array.from(triangles, ([id, own]): [number, Flat | Bent | null] => {
    const kept = own.flatMap(shares);
    if (!kept.length) return [id, null];
    const largest = kept.reduce((a, b) => b.area > a.area * 1.001 ? b : a), flat = (u: number, v: number) => weigh(largest.i, largest.at(u, v));
    const size = hypot(...minus(flat(1, 1), flat(0, 0))) || 1, stride = max(1, floor(kept.length / 64));
    if (kept.every(({ i }, n) => n % stride || [i, i + 1, i + 2].every(j =>
      flat(uv[2 * j], uv[2 * j + 1]).every((n, k) => abs(n - position[3 * j + k]) < 1e-4 * size)))) return [id, { flat }];
    const nodes = Array.from({ length: steps + 1 }, () => Array<Node>(steps + 1).fill(null));
    for (const { i, box, at } of kept) {
      const range = (axis: number) => {
        const all = [box[axis], box[2 + axis], box[4 + axis]].map(n => n * steps);
        return [max(0, ceil(min(...all) - 1e-6)), min(steps, floor(max(...all) + 1e-6))];
      };
      const [[c0, c1], [r0, r1]] = [range(0), range(1)];
      for (let c = c0; c <= c1; c++) for (let r = r0; r <= r1; r++) {
        const parts = nodes[c][r] ? null : at(c / steps, r / steps);
        if (parts?.every(n => n > -1e-5)) nodes[c][r] = weigh(i, parts);
      }
    }
    return [id, { nodes }];
  }));
});

const facing = (points: readonly Vector3[]) => points.reduce<Vector3>((sum, a, i) => plus(sum, cross(a, points[(i + 1) % points.length]), 0.5), [0, 0, 0]);

function lay(drawing: Drawing, [a, b, c, d, e, f]: Matrix, id: string) {
  const large = 100 * max(1, hypot(a, b), hypot(c, d));
  return `<g transform="matrix(${[a, -b, -c, d].map(n => n / large).join(" ")} ${e} ${-f})">` +
    markup(drawing, { width: 0, height: 0, scale: large, id }) + "</g>";
}

function bend(drawing: Drawing, [w, h]: Vector2, nodes: Bent["nodes"], shown: readonly (readonly boolean[])[]): Drawing {
  const steps = nodes.length - 1;
  const place = ([x, y]: Vector2): Vector2 => {
    const [u, v] = [x / w * steps, y / h * steps], c = max(0, min(steps - 1, floor(u))), r = max(0, min(steps - 1, floor(v)));
    const [s, t] = [u - c, v - r], corners = [nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1], nodes[c][r + 1]];
    const parts = [(1 - s) * (1 - t), s * (1 - t), s * t, (1 - s) * t];
    const mean = (k: number) => corners.reduce((sum, corner, i) => sum + parts[i] * (corner?.[k] ?? 0), 0);
    return [mean(0), mean(1)];
  };
  const cell = [w / steps, h / steps];
  return { layers: drawing.layers.flatMap(({ path: given, fill }) => {
    const path = gathered(given), [left, bottom, right, top] = bounds(path) ?? [0, 0, 0, 0];
    const [c0, r0] = [left / cell[0], bottom / cell[1]].map(n => max(0, floor(n + 1e-9)));
    const [c1, r1] = [right / cell[0], top / cell[1]].map(n => min(steps, ceil(n - 1e-9)));
    const runs: Vector3[] = [];
    let hidden = false;
    for (let r = r0; r < r1; r++) for (let c = c0, from: number | null = null; c <= c1; c++) {
      const open = c < c1 && shown[c][r];
      hidden ||= c < c1 && !open;
      if (open) from ??= c;
      else if (from !== null) runs.push([from, c, r]), from = null;
    }
    const kept = hidden ? runs.flatMap(([from, to, r]) => {
      const [x0, y0, x1, y1] = [from * cell[0], r * cell[1], to * cell[0], (r + 1) * cell[1]];
      return cut(path.contours, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 1e-9 * max(w, h));
    }) : path.contours;
    const contours = flatten({ contours: kept }, 0.02 * min(...cell)).map(({ points }): Contour => ({ closed: true, knots: points.flatMap((a, i) => {
      const b = points[(i + 1) % points.length], n = max(1, ceil(max(...cell.map((size, k) => abs(b[k] - a[k]) / size)) - 1e-6));
      return Array.from({ length: n }, (_, j): Knot => [...place(mix(a, b, j / n)), 0, 0, 0, 0]);
    }) }));
    if (!contours.length) return [];
    const middle: Vector2 = [(left + right) / 2, (bottom + top) / 2], o = place(middle);
    const [x, y] = [0, 1].map(k => {
      const [u, v] = place([middle[0] + (k ? 0 : cell[k] / 4), middle[1] + (k ? cell[k] / 4 : 0)]);
      return [(u - o[0]) / (cell[k] / 4), (v - o[1]) / (cell[k] / 4)] as const;
    });
    const map: Matrix = [...x, ...y, ...plus(plus(o, x, -middle[0]), y, -middle[1])];
    return [{ path: { contours }, fill: fill && repaint(fill, map) }];
  }) };
}

function stage(mesh: Mesh, view: Vector2, height: number) {
  const { look } = orbit(view), solid = shapes(mesh), { faces } = about(mesh), { sheets } = plan(faces);
  const parts = faces.flatMap(({ id, corners }, i): Shown[] => {
    const shape = solid.get(id);
    return shape ? [{ id, i, size: sheets[i].size, shape,
      points: shape.flat ? corners.map(uv => shape.flat(...uv)) : shape.nodes.flat().filter(node => node !== null) }] : [];
  });
  const all = parts.flatMap(({ points }) => points), middle = three(k => {
    const [low, high] = rangeOf(all.map(p => p[k]));
    return (low + high) / 2 || 0;
  });
  const seen = (p: Vector3) => look(minus(p, middle));
  const scale = 0.4 * min(width, height) / (all.reduce((most, p) => max(most, hypot(...seen(p))), 0) || 1);
  return { look, parts, scale, on: (p: Vector3) => times(seen(p), scale) };
}

function painted({ parts, on }: Scene, faces: Faces, pieces: Pieces | null | undefined) {
  const open = faces.some(({ neighbors }) => neighbors.includes(null));
  const front = (points: readonly Vector3[]) => facing(points)[2] > 1e-6, mint = "#77ebd6";
  const paint = (d: string, color: string) => `<path d="${d}" fill="${color}" stroke="${color}" stroke-width=".6"/>`;
  const edge = (d: string, near = false) => d && `<path d="${d}" fill="none" stroke="${mint}" stroke-opacity="${near ? 0.8 : 0.3}" stroke-width="1.2" stroke-linejoin="round"/>`;
  const flip = (points: readonly Vector3[]) => points.map(([x, y]): Vector2 => [x, -y]), art = new Map(pieces?.map(({ face, drawing }) => [face, drawing] as const));
  const drawn = parts.flatMap(({ id, i, size, shape, points }) => {
    const drawing = art.get(id), depth = (points: readonly Vector3[]) => points.reduce((sum, p) => sum + p[2] / points.length, 0);
    if (shape.flat) {
      const outline = points.map(on), near = front(outline), d = gp.trail(flip(outline), true);
      if (!near) return open ? [{ depth: depth(outline), svg: paint(d, behind) + edge(d) }] : [];
      const o = on(shape.flat(0, 0)), a = on(shape.flat(1, 0)), b = on(shape.flat(0, 1));
      const map: Matrix = [(a[0] - o[0]) / size[0], (a[1] - o[1]) / size[0], (b[0] - o[0]) / size[1], (b[1] - o[1]) / size[1], o[0], o[1]];
      return [{ depth: depth(outline), svg: paint(d, shade(facing(outline))) + (drawing ? lay(drawing, map, `f${i}-`) : "") + edge(d, true) }];
    }
    const nodes = shape.nodes.map(column => column.map(p => p && on(p))), fills = new Map<string, string>(), far: string[] = [];
    const cells = nodes.slice(1).map((_, c) => nodes[c].slice(1).map((_, r) => {
      const corners = [nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1], nodes[c][r + 1]].filter(node => node !== null);
      if (corners.length < 4) return null;
      const d = gp.trail(flip(corners), true), near = front(corners);
      if (near) {
        const color = shade(facing(corners));
        fills.set(color, (fills.get(color) ?? "") + d);
      } else far.push(d);
      return near;
    }));
    const steps = nodes.length - 1;
    let rim = "";
    for (let k = 0; k < steps; k++) for (const [c, r, from, to] of [
      [k, 0, [k, 0], [k + 1, 0]], [steps - 1, k, [steps, k], [steps, k + 1]],
      [k, steps - 1, [k, steps], [k + 1, steps]], [0, k, [0, k], [0, k + 1]],
    ] as const) if (cells[c][r]) rim += gp.trail(flip([nodes[from[0]][from[1]], nodes[to[0]][to[1]]].filter(node => node !== null)));
    return [
      ...(open && far.length ? [{ depth: -Infinity, svg: paint(far.join(""), behind) }] : []),
      ...(fills.size ? [{ depth: depth(nodes.flat().filter(node => node !== null)), svg: Array.from(fills, ([color, d]) => paint(d, color)).join("") +
        (drawing ? markup(bend(drawing, size, nodes, cells.map(column => column.map(near => near === true))), { width: 0, height: 0, id: `f${i}-` }) : "") + edge(rim, true) }] : []),
    ];
  });
  return drawn.toSorted((a, b) => a.depth - b.depth).map(({ svg }) => svg).join("");
}

function* marks(scene: Scene, faces: Faces, stand: ReturnType<typeof footing> | null | undefined) {
  for (const { id, i, shape } of scene.parts) {
    const steps = shape.flat ? 0 : shape.nodes.length - 1;
    const outline = faces[i].corners.map(([u, v]) => shape.flat ? shape.flat(u, v) : shape.nodes[round(u * steps)]?.[round(v * steps)]);
    const points = outline.filter(point => !!point).map(scene.on);
    if (points.length !== outline.length || !points.length || facing(points)[2] <= 0) continue;
    for (let i = 0; i < points.length; i++) {
      const at = mark(points);
      if (!at) break;
      if (stand && stand.tips.some(([x, y]) => {
        const [u, v] = [at[0] - stand.foot[0], at[1] - stand.foot[1]], t = clamp((x * u + y * v) / (x * x + y * y || 1));
        return hypot(u - t * x, v - t * y) < 15;
      })) {
        points.push(...points.splice(0, 1));
        continue;
      }
      if (struck(scene, faces, at)?.id === id) yield { id, at };
      break;
    }
  }
}

const footing = ({ look, on }: Scene, { x, y, z, origin }: Transform<3>) => ({
  foot: on(origin), near: look(z)[2] > 0, tips: [x, y, z].map(axis => times(look(axis), arm)),
});
export function tag(p: Pen, [x, y]: Vector2, id: number, chosen: boolean, ink: string, size: number) {
  if (chosen) p.circle(x, y, 8.5, { fill: "#ffb45c", lift: 1 });
  p.show(String(id), x - 16, y - 9, 32, 18, { color: chosen ? "#1a2023" : ink, size });
}

export function pin(initial: Pick<Solid, "face" | "across" | "up">, move: (pull: Pull, anywhere: boolean) => { readonly face?: number; readonly across: number; readonly up: number } | undefined): Handler {
  const anywhere = !typeOf("face") && !typeOf("across") && !typeOf("up");
  return p => {
    const next = p.dx || p.dy ? move(p, anywhere) : initial;
    if (next) return anywhere ? next : { across: next.across, up: next.up };
  };
}

export function turn(rotation: number, ways: Vector4, tip: Vector2): Handler {
  let near = rotation;
  return ({ dx, dy }) => {
    if (!dx && !dy) return { rotation };
    const [x, y] = along(inverse([...ways, 0, 0]), plus(tip, [dx, -dy])), degrees = atan2(y, x) / degree;
    if (!Number.isFinite(degrees)) return;
    near = degrees + 360 * round((near - degrees) / 360);
    return { rotation: moved(rotation, near - rotation, 1, { stops: 45 }) };
  };
}

export function grip(p: Pen, at: Vector2, onDrag: Handler, cross = false) {
  handle(p, at, { cross, port: cross ? ["across", "up"] : "rotation", dot: cross ? "#fffdf3" : "#ff7a66", onDrag });
}

export function solid(node: Orbit, { mesh, height, chosen, pieces, placed, preview, face, across, up, rotation }: Solid) {
  const [cx, cy] = [width / 2, height / 2], faces = mesh ? about(mesh).faces : [], scene = mesh && faces.length ? stage(mesh, node.view, height) : null;
  const board = gp.div().size(width, height).relative().overflowHidden().child(canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!scene) p.show(null, 0, 0, width, height);
  }));
  if (!scene) return board;
  const tall = min(width, height), opacity = preview ? 0.48 : 1;
  board.child(gp.svg(`<svg viewBox="${-cx} ${-tall / 2} ${width} ${tall}">${painted(scene, faces, pieces)}</svg>`, { width, height: tall })
    .absolute().left(0).top(cy - tall / 2).opacity(opacity));
  const stand = placed && footing(scene, placed), spot: Vector2 = stand ? [cx + stand.foot[0], cy - stand.foot[1]] : [cx, cy];
  const end = (tip: Numbers): Vector2 => [spot[0] + tip[0], spot[1] - tip[1]];
  board.child(canvas(width, height, p => {
    for (const { id, at: [x, y] } of marks(scene, faces, stand)) tag(p, [cx + x, cy - y], id, id === chosen, "#fffdf3", 12);
  }).absolute().inset(0).opacity(opacity));
  return board.child(canvas(width, height, p => {
    p.rect(0, 0, width, height, { onDrag: spin(node), cursor: "grab" });
    if (!stand || rotation === undefined) return;
    const dim = stand.near ? "" : "70";
    for (const [i, tip] of [...stand.tips.entries()].toSorted(([, a], [, b]) => a[2] - b[2])) {
      if (stand.near) p.path([spot, end(tip)], { stroke: "#0c1517c0", width: 4.6 });
      p.path([spot, end(tip)], { stroke: axisGlow[i] + dim, width: 2.4 });
    }
    const [x, y] = stand.tips;
    if (hypot(x[0], x[1]) > 16) {
      const c = Math.cos(rotation * degree) / arm, s = Math.sin(rotation * degree) / arm;
      const flat = (i: number) => c * x[i] - s * y[i], up = (i: number) => s * x[i] + c * y[i];
      grip(p, end(x), turn(rotation, [flat(0), flat(1), up(0), up(1)], [x[0], x[1]]));
    }
    grip(p, spot, pin({ face, across, up }, ({ dx, dy }, anywhere) => {
      const best = struck(scene, faces, [stand.foot[0] + dx, stand.foot[1] - dy], anywhere ? undefined : face);
      if (!best) return;
      const [across, up] = best.uv.map((n, i) => fraction(n, best.size[i] * scene.scale));
      return { face: best.id, across, up };
    }), true);
  }).absolute().inset(0));
}

export const fraction = (n: number, length: number) => moved(0, n * length, 1 / length, { stops: 0.5 });

function* triangles({ parts, on }: Scene, faces: Faces, only?: number | null) {
  const { cells } = plan(faces);
  for (const { id, i, size, shape } of parts) {
    if (only !== undefined && id !== only) continue;
    const point = (uv: Vector2, at: Vector3): Corner => ({ uv, at: on(at) });
    if (shape.flat) for (const { points } of cells.filter(({ face }) => face === i)) {
      const [first, ...rest] = points.map(([x, y]): Vector2 => [x / size[0], y / size[1]]).map(uv => point(uv, shape.flat(...uv)));
      for (let k = 1; k < rest.length; k++) yield { id, size, corners: [first, rest[k - 1], rest[k]] as const };
    } else {
      const steps = shape.nodes.length - 1, nodes = shape.nodes.map((column, c) => column.map((at, r) => at && point([c / steps, r / steps], at)));
      for (let c = 0; c < steps; c++) for (let r = 0; r < steps; r++)
        for (const [a, b, d] of [[nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1]], [nodes[c][r], nodes[c + 1][r + 1], nodes[c][r + 1]]])
          if (a && b && d) yield { id, size, corners: [a, b, d] as const };
    }
  }
}

function shares(corners: Corners, hand: Vector2) {
  const [a, b, c] = corners.map(({ at }) => at), [one, two, out] = [b, c, hand].map(p => [p[0] - a[0], p[1] - a[1]]);
  const area = one[0] * two[1] - one[1] * two[0];
  const s = (out[0] * two[1] - out[1] * two[0]) / area, t = (one[0] * out[1] - one[1] * out[0]) / area;
  let best: { readonly away: number; readonly parts: Vector3 } = { away: 0, parts: [1 - s - t, s, t] };
  if (s >= 0 && t >= 0 && s + t <= 1) return best;
  best = { ...best, away: Infinity };
  for (const k of [0, 1, 2]) {
    const n = (k + 1) % 3, from = corners[k].at, way = minus(corners[n].at, from), long = way[0] ** 2 + way[1] ** 2;
    const on = long ? clamp(((hand[0] - from[0]) * way[0] + (hand[1] - from[1]) * way[1]) / long) : 0;
    const away = distance(plus(from, way, on), hand);
    if (away < best.away) best = { away, parts: three(i => i === k ? 1 - on : i === n ? on : 0) };
  }
  return best;
}

function struck(scene: Scene, faces: Faces, hand: Vector2, only?: number | null) {
  let best: Struck | null = null;
  for (const { id, size, corners } of triangles(scene, faces, only)) {
    const { away, parts } = shares(corners, hand), weigh = (read: (corner: Corner) => number) => parts.reduce((sum, part, i) => sum + part * read(corners[i]), 0);
    const depth = weigh(({ at }) => at[2]);
    if (!best || away < best.away - 1e-6 || away <= best.away + 1e-6 && depth > best.depth)
      best = { away, depth, id, size, uv: [weigh(({ uv }) => uv[0]), weigh(({ uv }) => uv[1])] };
  }
  return best;
}
