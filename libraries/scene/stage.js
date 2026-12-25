import { clamp, gp, instruments, transforms, ui, vectors } from "@gemma/core";
import { orbit } from "./orbit.js";
import { coordinates, free, hold, neighbors, shrink, sizeFor, whole, windowHeight, zoomKeys } from "./table.js";

const square = 26, width = 270, height = 7 * instruments.jack - 34, middle = [width / 2, height / 2 - 6], reach = [4, 3, 4];
const windows = [height + 6, height + 6 + instruments.jack], tall = windows[1] + windowHeight;
const ring = 76, largest = 2.2, plate = [width - 60, height - 34];
const { dot, minus, plus, times } = vectors, { right, up, toward } = orbit([30, 22]);
export const project = v => [dot(right, v), -dot(up, v)];

function gimbal([, y, z]) {
  const outer = transforms.from({ rotation: [0, 0, z] }), inner = transforms.from({ rotation: [0, y, z] });
  return [[inner.y, inner.z], [outer.z, outer.x], [[1, 0, 0], [0, 1, 0]]];
}
const around = ([from, to], degrees) => {
  const angle = degrees * Math.PI / 180;
  return plus(times(from, Math.cos(angle)), to, Math.sin(angle));
};

const turning = i => ({ config, start, dx, dy, turned }) => {
  if (!dx && !dy) return {};
  const hoop = gimbal(start.rotation)[i], on = degrees => times(project(around(hoop, degrees)), ring);
  const hand = plus(on(start.rotation[i]), [dx, dy]), away = degrees => Math.hypot(...minus(on(degrees), hand)), before = config.rotation[i];
  let best = before, least = Infinity;
  for (let angle = before - 180; angle < before + 180; angle++) {
    const far = away(angle) + 0.04 * Math.abs(angle - before);
    if (far < least) [best, least] = [angle, far];
  }
  for (const way of [-1, 1]) while (away(best + way) < away(best)) best += way;
  let [low, high] = [best - 1, best + 1];
  while (high - low > 1e-4) {
    const third = (high - low) / 3;
    if (away(low + third) < away(high - third)) high -= third;
    else low += third;
  }
  return { rotation: start.rotation.map((n, j) => j === i ? turned(low, before) : n) };
};

function slide(axes) {
  const ways = axes.map(i => project([0, 1, 2].map(j => i === j ? 1 : 0))), [a, b] = ways, area = a[0] * b[1] - a[1] * b[0];
  return ({ start, dx, dy, moved, data: size }) => {
    if (!dx && !dy) return {};
    const unit = size / square, by = [(dx * b[1] - dy * b[0]) / area, (dy * a[0] - dx * a[1]) / area], position = [...start.position];
    axes.forEach((i, j) => {
      const at = position[i] + start.pivot[i], limit = reach[i] * size, long = Math.hypot(...ways[j]);
      if (by[j]) position[i] = moved(position[i], (clamp(at + by[j] * unit, -limit, limit) - at) * long / unit, unit / long);
    });
    return { position, square: size };
  };
}
export const actions = {
  tilt: turning(0), swivel: turning(1), roll: turning(2), floor: slide([0, 2]), lift: slide([0, 1]),
  resize({ start, dx, dy, moved, data: { axis, way, unit } }) {
    const scale = [...start.scale];
    scale[axis] = moved(scale[axis], dx * way[0] + dy * way[1], unit);
    return { scale };
  },
};

export function stage({ position, rotation, scale, pivot, connected, square: chosen, whole: held, result }) {
  const present = [position, rotation, scale, pivot].every(value => value !== null);
  const size = present ? sizeFor({ position, pivot, square: chosen }, reach) : chosen;
  const steps = neighbors(size, next => !present || sizeFor({ position, pivot, square: next }, reach) === next);
  const hub = present && position.map((n, i) => (n + pivot[i]) / size);
  const offset = present ? project(hub).map((v, i) => clamp(v * square, i ? 80 - height / 2 : -42, i ? height / 2 - 80 : 42) - v * square) : [0, 0];
  const px = v => project(v).map((n, i) => middle[i] + offset[i] + n * square);
  const { axisInk: colors, axisGlow } = instruments;

  const room = instruments.face(width, height, p => {
    const { path, line } = p;
    p.opening(0, 0, width, height, { fill: "#f7f3e4" });
    let floor = "";
    for (let i = -4; i <= 4; i++) {
      if (i) floor += gp.trail([px([i, 0, -4]), px([i, 0, 4])]) + gp.trail([px([-4, 0, i]), px([4, 0, i])]);
    }
    path(floor, "#b9d3cf", 0.9);
    [[4, 0, 0], [0, 3.6, 0], [0, 0, 4]].forEach((end, i) => {
      line(...px(i === 1 ? [0, 0, 0] : times(end, -1)), ...px(end), colors[i] + "80", 1.2);
    });
  });

  const frame = instruments.face(width, tall, p => {
    zoomKeys.paint(p, ...plate, steps);
    whole(p, windows[0], held, true);
    coordinates(p, windows[1], result, 3);
  });

  const inside = () => gp.div().absolute().left(3).top(3).size(width - 6, height - 6).overflowHidden();
  const board = gp.div().sizeFull().relative().child(room.absolute().left(0).top(0).size(width, height));
  if (present) {
    const [x, y] = px(hub), foot = px([hub[0], 0, hub[2]]);
    const hoops = gimbal(rotation), turns = free(connected, "rotation");
    const beads = hoops.map((hoop, i) => plus([x, y], project(around(hoop, rotation[i])), ring));
    const slides = free(connected, "position");

    const uniform = typeof scale === "number" ? [scale, scale, scale] : scale, k = shrink(uniform, largest);
    const basis = transforms.from({ rotation });
    const turned = transforms.from({ rotation, scale: uniform.map(n => n * k) });
    const at = v => px(plus(hub, transforms.direction(turned, plus(v, pivot, -1 / size))));
    const tags = [];
    for (const [axis, key] of ["x", "y", "z"].entries()) {
      const ray = project(basis[key]), length = Math.hypot(...ray);
      if (length < 0.2) continue;
      const tip = at([0, 1, 2].map(j => j === axis ? 1 : 0));
      const center = [0, 18, -18, 36, -36].map(offset => {
        const [u, v] = plus(plus([x, y], ray, (ring + 32) / length), [-ray[1], ray[0]], offset / length);
        return [Math.max(21, Math.min(width - 21, u)), Math.max(13, Math.min(height - 36, v))];
      }).find(([u, v]) => ![...beads, foot, ...tags.map(t => t.center)].some(([a, b]) =>
        Math.abs(u - a) < 37 && Math.abs(v - b) < 21));
      if (!center) continue;
      tags.push({ axis, tip, center, way: times(ray, 1 / length), unit: 1 / (square * k * length) });
    }
    const hang = p => {
      const { draw, path, line } = p, { linear } = gp;
      line(...foot, x, y, "#0c1517", 4.5);
      line(...foot, x, y, instruments.low, 2);

      const hoop = (i, near) => {
        let d = "", open = false;
        for (let a = 0; a <= 360; a += 6) {
          const v = around(hoops[i], a), shown = dot(toward, v) >= -0.001 === near;
          if (shown) d += (open ? "L" : "M") + gp.point(plus([x, y], project(v), ring));
          open = shown;
        }
        path(d, colors[i] + (near ? "de" : "55"), near ? 2 : 1.4);
      };
      [2, 1, 0].forEach(i => hoop(i, false));

      for (let i = 0; i < 3; i++) for (const sign of [-1, 1]) {
        const corner = (m, n) => { const v = [0, 0, 0]; v[i] = sign; v[(i + 1) % 3] = m; v[(i + 2) % 3] = n; return v; };
        const normal = transforms.normal(turned, corner(0, 0));
        if (dot(toward, normal) <= 1e-6) continue;
        const outline = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)].map(at);
        draw.path(gp.trail(outline, true), {
          fill: instruments.tint("#d98d25", 0.35 * normal[1] - 0.3 * (1 - normal[2])), stroke: "#845520", strokeWidth: 1, round: true,
        });
      }
      [[1, 0, 0], [0, 1, 0], [0, 0, 1]].forEach((axis, i) => {
        const from = at([0, 0, 0]), to = at(times(axis, 1.4));
        if (Math.hypot(to[0] - from[0], to[1] - from[1]) < 1) return;
        line(...from, ...to, "#0c1517b0", 4.5);
        line(...from, ...to, axisGlow[i], 2.4);
      });
      [2, 1, 0].forEach(i => hoop(i, true));

      for (const { axis, tip, center: [cx, cy] } of tags) {
        line(...tip, cx, cy, colors[axis] + "90", 1);
        draw.rect(cx - 17, cy - 9, 34, 18, { radius: 3, fill: "#fffdf2", stroke: colors[axis] });
        p.number(uniform[axis], { x: cx - 15, y: cy, width: 30, color: colors[axis], align: "middle", size: 12, digits: 4 });
      }
      const bead = ([cx, cy], r, color, on) => {
        draw.circle(cx, cy, r + 1.4, { fill: "#0c1517" });
        draw.circle(cx, cy, r, { fill: on ? linear(instruments.tint(color, 0.45), color) : linear("#dfe4e5", "#8d999c") });
      };
      beads.forEach((at, i) => bead(at, 5.6, axisGlow[i], turns));
      bead(foot, 4.6, "#b7c1c3", slides);
      p.disc(x, y, 6.5, slides ? "brass" : "steel");
    };
    const grips = inside(), handle = ([cx, cy], side, action, data) => {
      const grip = gp.div().absolute().left(cx - 3 - side / 2).top(cy - 3 - side / 2).size(side);
      grips.child(action ? grip.cursor("grab").onDrag(ui.action(action, data)) : hold(grip, "rotation"));
    };
    if (slides) grips.child(gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("floor", size)));
    if (free(connected, "scale")) for (const { axis, center: [cx, cy], way, unit } of tags) {
      grips.child(gp.div().absolute().left(cx - 20).top(cy - 13).size(34, 20).cursor("grab")
        .onDrag(ui.action("resize", { axis, way, unit })));
    }
    if (slides) handle(foot, 24, "floor", size);
    beads.forEach((at, i) => handle(at, 24, turns && ["tilt", "swivel", "roll"][i]));
    if (slides) handle([x, y], 26, "lift", size);
    board.child(inside().child(instruments.face(width, height, hang).absolute().left(-3).top(-3).size(width, height)));
    board.child(frame.absolute().inset(0)).child(grips);
  } else board.child(frame.absolute().inset(0));
  zoomKeys.mount(board, ...plate, steps);
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at: (windows[0] + windowHeight / 2) / tall }),
    { output: "position", at: (windows[1] + windowHeight / 2) / tall });
}
