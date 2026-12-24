import { gp, instruments, ui } from "@gemma/core";
import { blend, digits, ladder, light, turned } from "./viewer.js";
import { grip } from "@gemma/graphics/board.js";

const { abs, cos, floor, hypot, max, min, round, sin, sqrt } = Math;
export const glassWidth = 322;
const width = glassWidth, height = 228, center = [126, 112], radius = 94;
const jacks = { path: 24, mesh: 74, faces: 144 };
export const grasp = 18;
export const turnGlass = drag => turned(drag, [width, height]);
const mostPaths = 4000, mostSides = 8000, mostCells = 400, mostPairs = 2e5, shades = 12;

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const mix = (a, b, t) => a.map((n, i) => n + (b[i] - n) * t);
const unit = n => n.map(x => x / (sqrt(dot(n, n)) || 1));
const spanOf = ({ stops }) => [stops[0].u, stops.at(-1).u];
const short = ([p, q]) => mix(p, q, min(1, 2 / (hypot(q[0] - p[0], q[1] - p[1]) || 1)));
const text = ([x, y]) => x.toFixed(2) + " " + y.toFixed(2);

export function sight([around, above], middle, reach) {
  const [a, b] = [around, above].map(n => n * Math.PI / 180), scale = radius / reach;
  const right = [cos(a), 0, -sin(a)], up = [-sin(a) * sin(b), cos(b), -cos(a) * sin(b)];
  const x0 = center[0] - scale * dot(middle, right), y0 = center[1] + scale * dot(middle, up);
  return {
    right, up, scale, toward: [sin(a) * cos(b), sin(b), cos(a) * cos(b)],
    at: ([x, y, z]) => [
      x0 + scale * (x * right[0] + y * right[1] + z * right[2]), y0 - scale * (x * up[0] + y * up[1] + z * up[2]),
    ],
  };
}

function layers(shapes, [dx, dy], open = false) {
  const spans = shapes.map(shape => {
    const points = shape.map(([x, y]) => [x * dy - y * dx, x * dx + y * dy]), across = points.map(point => point[0]);
    return { points, low: across.reduce((a, b) => min(a, b)), high: across.reduce((a, b) => max(a, b)) };
  });
  const gap = 1e-6 * spans.reduce((most, { low, high }) => max(most, high - low), 0);
  function near({ points }, at) {
    let sum = 0, sides = 0;
    for (let i = open ? 1 : 0; i < points.length; i++) {
      const [a, from] = points[(i || points.length) - 1], [b, to] = points[i];
      if (a <= at !== b <= at) sum += from + (to - from) * (at - a) / (b - a), sides++;
    }
    return sum / sides;
  }
  function rank(span) {
    if (span.rank !== undefined) return span.rank;
    span.rank = 0;
    for (const other of spans) {
      const low = max(span.low, other.low), high = min(span.high, other.high);
      if (other === span || high - low <= gap) continue;
      const at = (low + high) / 2;
      if (near(other, at) < near(span, at)) span.rank = max(span.rank, rank(other) + 1);
    }
    return span.rank;
  }
  const found = [];
  spans.forEach((span, i) => (found[rank(span)] ??= []).push(i));
  return found.filter(Boolean);
}

export function thinned(loops) {
  for (let gap = 0.2; ; gap *= 2) {
    const kept = loops.map(loop => {
      let last = null;
      return loop.filter(point => !(last && hypot(point[0] - last[0], point[1] - last[1]) < gap) && (last = point));
    });
    if (kept.reduce((sum, loop) => sum + loop.length + 1, 0) <= mostSides) return kept;
  }
}

function inside(loops, [x, y]) {
  let found = false;
  for (const loop of loops) loop.forEach(([ax, ay], i) => {
    const [bx, by] = loop[(i + 1) % loop.length];
    if (ay <= y !== by <= y && x < ax + (bx - ax) * (y - ay) / (by - ay)) found = !found;
  });
  return found;
}

function within(list, value, of) {
  let low = 0, high = list.length - 1;
  if (!(value >= of(list[low]) && value <= of(list[high]))) return null;
  while (high - low > 1) {
    const k = (low + high) >> 1;
    if (of(list[k]) <= value) low = k;
    else high = k;
  }
  const from = of(list[low]), to = of(list[high]);
  return { k: high, t: to > from ? (value - from) / (to - from) : 0 };
}

export function rimsOf({ corners }) {
  const seen = new Set(), loops = [];
  for (const { wall: first } of corners) {
    if (!first || seen.has(first)) continue;
    const loop = [];
    for (let wall = first; !seen.has(wall); wall = wall.after) seen.add(wall), loop.push(...wall.stops.slice(1).map(stop => stop.point));
    loops.push(loop);
  }
  return loops;
}

export const paintSolid = (p, look, bodies) => [true, false].some(sorted => {
  const paths = picture(look, bodies, sorted);
  if (paths.length > mostPaths) return false;
  for (const [d, options] of paths) p.draw.path(d, options);
  return true;
});
function picture(look, bodies, sorted) {
  const { ivory, mint } = instruments, { at, scale, toward } = look, seen = [], paths = [];
  const fill = (d, options) => paths.push([d, options]), path = (d, stroke, strokeWidth) => fill(d, { stroke, strokeWidth, round: true });
  const order = (shapes, times, ...rest) => sorted && shapes.length > 1 && shapes.length ** 2 * times <= mostPairs ? layers(shapes, ...rest) : [shapes.map((_, i) => i)];
  const lines = (pieces, color, weight) => {
    for (let i = 0; i < pieces.length; i += mostSides / 2) path(pieces.slice(i, i + mostSides / 2).join(""), color, weight);
  };
  const shadeOf = way => {
    const n = unit(way), glow = light[0] * dot(n, look.right) + light[1] * dot(n, look.up) + light[2] * dot(n, toward);
    return blend("#1a4742", "#5fb9a2", round(shades * max(0, 0.35 + 0.65 * glow)) / shades);
  };

  const solids = bodies.map(body => {
    const { section, shares, place } = body, spots = shares.map(() => []), spot = (point, ring) => spots[ring][point] ??= at(place(point, ring));
    const strips = section.walls.flatMap(wall => wall.stops.slice(1).map((b, i) => ({ wall, a: wall.stops[i], b, i })));
    const facing = body.bands.map((_, i) => strips.map(({ a, b }) => {
      const from = spot(a.point, i), to = spot(b.point, i), far = spot(b.point, i + 1), near = spot(a.point, i + 1);
      const area = (far[0] - from[0]) * (near[1] - to[1]) - (far[1] - from[1]) * (near[0] - to[0]);
      return area < -1e-6 ? 1 : area > 1e-6 ? -1 : 0;
    }));
    const narrow = new Set(section.walls.filter(wall => spanOf(wall).reduce((from, to) => to - from) * wall.length * scale < 3));
    return { ...body, strips, spot, facing, narrow, rims: section.caps.map(rimsOf), ends: [] };
  });

  function paintBand({ body, i, toward, normal }) {
    const { flat, strips, spot, facing, closed, narrow, wallId } = body, last = facing.length - 1, sides = facing[i], runs = [];
    const shown = k => sides[k] > 0 || sides[k] < 0 && strips[k].wall.open;
    strips.forEach(({ a }, k) => {
      if (!shown(k)) return;
      if (k && shown(k - 1) && sides[k - 1] === sides[k] && strips[k - 1].b.point === a.point) runs.at(-1).push(k);
      else runs.push([k]);
    });
    const ahead = (k, step) => {
      for (let j = i + step; j >= 0 && j <= last; j += step) if (facing[j][k]) return facing[j][k];
    };
    const plain = runs.reduce((sum, run) => sum + run.length, 0) > mostCells, painted = [];
    for (const layer of order(runs.map(run => [flat(strips[run[0]].a.point), ...run.map(k => flat(strips[k].b.point))]), bands.length, toward, true)) {
      const fills = new Map(), faint = [], strong = [], ends = [[], []], quads = [];
      for (const k of layer.flatMap(index => runs[index])) {
        const { wall, a, b, i: step } = strips[k], from = spot(a.point, i), to = spot(b.point, i), far = spot(b.point, i + 1), near = spot(a.point, i + 1);
        const n = normal(a), m = normal(b), side = sides[k], color = side > 0 ? shadeOf(n.map((x, axis) => x + m[axis])) : "#1d3435", quad = [from, to, far, near];
        if (!fills.has(color)) fills.set(color, []);
        fills.get(color).push("M" + quad.map(text).join("L") + "Z");
        quads.push(quad), seen.push({ id: wallId(wall), i, loops: [quad] });
        if (plain) continue;
        const line = (a, b, border) => {
          if (border) strong.push("M" + text(a) + "L" + text(b));
          else if (min(hypot(to[0] - from[0], to[1] - from[1]), hypot(near[0] - from[0], near[1] - from[1])) > 3) faint.push("M" + text(a) + "L" + text(b));
        };
        const starts = !step || sides[k - 1] !== side, stops = step === wall.stops.length - 2 || sides[k + 1] !== side;
        if (!narrow.has(wall)) {
          line(from, near, starts);
          if (stops) line(to, far, true);
          if (starts) ends[0].push([from, near]), ends[1].push([near, from]);
          if (stops) ends[0].push([to, far]), ends[1].push([far, to]);
        }
        line(from, to, !i || ahead(k, -1) === -side);
        if (i === last || ahead(k, 1) === -side) line(near, far, true);
      }
      for (const [color, pieces] of fills) for (let i = 0; i < pieces.length; i += mostSides / 5)
        fill(pieces.slice(i, i + mostSides / 5).join(""), { fill: color, stroke: color, strokeWidth: 0.6 });
      lines(faint, mint + "48", 0.7);
      lines(strong, mint, 1.6);
      const joints = [];
      for (const end of [0, 1]) for (const own of ends[end]) {
        const others = body.ends.at((end ? i + 1 : i - 1) % facing.length)?.[1 - end], far = ([[x, y]]) => hypot(x - own[0][0], y - own[0][1]);
        const next = others?.reduce((best, line) => far(line) < far(best) ? line : best, others[0]);
        if (next && far(next) < 2) joints.push("M" + [short(own), own[0], next[0], short(next)].map(text).join("L"));
      }
      lines(joints, mint, 1.6);
      painted.push({ ends, quads });
    }
    body.ends[i] = [0, 1].map(end => painted.flatMap(({ ends }, layer) => ends[end].filter(line =>
      !painted.slice(layer + 1).some(({ quads }) => inside(quads, short(line))))));
    if (closed) return;
    if (!i) paintCap(body, false, 0);
    if (i === last) paintCap(body, true, last + 1);
  }
  function paintCap(body, end, ring) {
    const normal = body.outward(end);
    if (!body.section.caps.length || dot(normal, toward) < 1e-6) return;
    const caps = body.rims.map(loops => loops.map(loop => loop.map(point => body.spot(point, ring))));
    const d = thinned(caps.flat()).map(loop => "M" + loop.map(text).join("L") + "Z").join("");
    fill(d, { fill: shadeOf(normal), nonzero: true });
    path(d, mint, 1.6);
    caps.forEach((loops, i) => seen.push({ id: body.capId(body.section.caps[i], end), i: ring, loops }));
  }

  const bands = solids.flatMap(body => body.bands.map((band, i) => ({ ...band, body, i })));
  for (const layer of order(bands.map(band => band.plan), 1, toward)) for (const k of layer) paintBand(bands[k]);

  function stamp(id, [long, high], room, v0, center, on) {
    const glyphs = [...String(id)], pitch = 0.76, wide = 0.6 + pitch * (glyphs.length - 1), w = wide / 2;
    const tall = 0.42 * min(high, room * 0.6 / wide);
    if (tall * scale < 9) return;
    const u0 = center(w * tall / long), place = ([x, y]) => on(u0 + x * tall / long, v0 + y * tall / high);
    const frame = [[-w, 0], [w, 0], [0, -0.5], [0, 0.5], [-w, -0.5], [w, -0.5], [w, 0.5], [-w, 0.5]].map(place);
    const clear = ({ at, ring }) => {
      const top = seen.findLast(({ loops }) => inside(loops, at));
      return top?.id === id && abs(top.i - ring) <= 1;
    };
    if (!frame.every(spot => spot && clear(spot))) return;
    const [left, right, bottom, up] = frame.map(spot => spot.at), small = min(hypot(right[0] - left[0], right[1] - left[1]) / wide, hypot(up[0] - bottom[0], up[1] - bottom[1]));
    if (small < 9) return;
    const strokes = glyphs.flatMap((glyph, i) => (glyph === "-" ? [[[-0.2, 0], [0.2, 0]]] : digits[glyph])
      .map(stroke => stroke.map(([x, y]) => place([x + (i - (glyphs.length - 1) / 2) * pitch, y])).filter(Boolean)));
    path(strokes.map(stroke => "M" + stroke.map(({ at }) => text(at)).join("L")).join(""), ivory, min(2.2, 0.6 + small * 0.05));
  }
  const middle = ({ stops }, normal) => half => {
    const normals = stops.map(stop => unit(normal(stop)));
    const facing = u => {
      const { k, t } = within(stops, u - floor(u), stop => stop.u);
      return mix(normals[k - 1], normals[k], t);
    };
    let best = { score: -Infinity };
    for (let k = 1; k < stops.length; k++) for (const u of [(stops[k - 1].u + stops[k].u) / 2, stops[k].u]) {
      const [before, at, after] = [u - half, u, u + half].map(facing);
      const score = min(dot(before, toward), dot(at, toward), dot(after, toward)) * (1 + dot(before, after));
      if (score > best.score) best = { score, u };
    }
    return best.u;
  };
  for (const body of solids) {
    const { section, shares, length, strips, facing, spot, mark = 0.5 } = body, home = shares.findIndex((share, i) => i && share >= mark);
    let first = 0;
    for (const wall of section.walls) {
      const id = body.wallId(wall), own = first, [from, to] = spanOf(wall), loop = wall.after === wall && to - from === 1;
      first += wall.stops.length - 1;
      if (home < 1 || mark < shares[0]) continue;
      const room = wall.length * (loop ? 0.7 : to - from), center = loop ? middle(wall, body.bands[home - 1].normal) : () => (from + to) / 2;
      stamp(id, [wall.length, length], room, mark, center, (u, v) => {
        const across = within(wall.stops, loop ? u - floor(u) : u, stop => stop.u), along = within(shares, v, share => share);
        if (!across || !along || facing[along.k - 1][own + across.k - 1] !== 1) return null;
        const { a, b } = strips[own + across.k - 1], [low, high] = [along.k - 1, along.k].map(ring => mix(spot(a.point, ring), spot(b.point, ring), across.t));
        return { at: mix(low, high, along.t), ring: along.k - 1 };
      });
    }
    if (body.closed || !section.box) continue;
    const [left, bottom, w, h] = section.box;
    for (const cap of section.caps) for (const end of [false, true])
      stamp(body.capId(cap, end), [w, h], w, 0.5, () => 0.5, (u, v) => ({ at: at(body.onCap([left + (end ? u : 1 - u) * w, bottom + v * h], end)), ring: end ? shares.length - 1 : 0 }));
  }
  return paths;
}

export function solidGlass({ preview, mesh, faces, scale, fault }, paint, handles = []) {
  const { amber, low, tint } = instruments, { linear } = gp;
  const panel = instruments.face(width, height, p => {
    const { draw, path, text: print } = p, mint = instruments.mint;
    p.well(0, 0, width, height);
    print(12, jacks.path + 5, "Path", low, 13, "start", undefined, false);
    if (preview) {
      draw.rect(width - 73, 14, 61, 17, { radius: 2, stroke: "#688680" });
      print(width - 43, 26, "PREVIEW", low, 10);
    }
    for (const [y, name, value] of [
      [jacks.mesh, "Mesh", mesh ? mesh.vertices / 3 + " tris" : "—"], [jacks.faces, "Faces", faces ? String(faces.length) : "—"],
    ]) {
      print(width - 12, y - 2, name, mint, 13, "end");
      print(width - 12, y + 12, value, low, 11, "end");
    }
    if (scale) {
      const bar = ladder(46 / scale), length = bar * scale;
      path(`M${width - 12} ${height - 17}v5h${(-length).toFixed(2)}v-5`, low, 1.4);
      print(width - 12, height - 22, instruments.formatNumber("default", bar, { compact: true }).text, low, 11, "end");
    }
    paint(p);
    if (fault) print(...center, fault, low, fault === "—" ? 24 : 14);
    handles.forEach(({ at: [x, y], way }, i) => {
      if (handles.slice(i + 1).some(({ at }) => hypot(at[0] - x, at[1] - y) < 4)) return;
      if (!way) {
        draw.circle(x, y, 5.6, { fill: "#12191b" });
        draw.circle(x, y, 4.4, { fill: linear(tint(amber, 0.4), amber) });
        return;
      }
      const on = (far, side) => text([x + far * way[0] - side * way[1], y + far * way[1] + side * way[0]]);
      const head = `M${on(8, 0)}L${on(-4.5, 6)}L${on(-2, 0)}L${on(-4.5, -6)}Z`;
      draw.path(head, { fill: "#12191b", stroke: "#12191b", strokeWidth: 2.6, round: true });
      draw.path(head, { fill: tint(amber, 0.15) });
    });
  });
  const glass = gp.div().sizeFull().relative()
    .child(gp.div().absolute().inset(0).child(panel).cursor("grab").onDrag(ui.action("turn")))
    .children(handles.map(({ at, action }) => grip(at, action, grasp / 2)));
  return [{ input: "path", at: jacks.path }, { output: "mesh", at: jacks.mesh }, { output: "faces", at: jacks.faces }]
    .reduce((part, { at, ...port }) => ui.ports(part, { ...port, at: at / height }), ui.fixed(width, height, glass));
}
