import { gp, instruments, transforms, ui } from "@gemma/core";
import {
  axisFree, clamp, coordinates, drags, free, hold, neighbors, point, shrink, sizeFor, sizes, snap, whole, windowHeight, wound, zoomKeys,
} from "./table.js";

const square = 21, width = 270, height = 190, middle = [width / 2, height / 2 - 6], reach = [4, 3, 4];
const windows = [height + 6, height + 10 + windowHeight], tall = windows[1] + windowHeight;
const ring = 62, largest = 2.2, plate = [width - 60, height - 34];
export const beam = ["#ff7a66", "#5fdc92", "#6fb4ff"];

const yaw = 30 * Math.PI / 180, pitch = 22 * Math.PI / 180;
const right = [Math.cos(yaw), 0, -Math.sin(yaw)];
const up = [-Math.sin(yaw) * Math.sin(pitch), Math.cos(pitch), -Math.cos(yaw) * Math.sin(pitch)];
export const toward = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const add = (a, b, k = 1) => a.map((n, i) => n + k * b[i]);
const times = (a, k) => a.map(n => n * k);
export const project = v => [dot(right, v), -dot(up, v)];

function gimbal([, y, z]) {
  const outer = transforms.from({ rotation: [0, 0, z] }), inner = transforms.from({ rotation: [0, y, z] });
  return [[inner.y, inner.z], [outer.z, outer.x], [[1, 0, 0], [0, 1, 0]]];
}
const around = ([from, to], degrees) => {
  const angle = degrees * Math.PI / 180;
  return add(times(from, Math.cos(angle)), to, Math.sin(angle));
};
const loose = (connected, i) => [0, 1, 2].slice(i).every(j => axisFree(connected, "rotation", j));

const parts = {
  resize({ start, dx, dy, data: { axis, lever } }) {
    const scale = [...start.scale];
    scale[axis] = snap(scale[axis] + 34 * dx * lever[0] + 20 * dy * lever[1], 0.01);
    return { scale };
  },
};
["tilt", "swivel", "roll"].forEach((name, i) => {
  parts[name] = ({ config, start, shift, dx, dy }) => {
    const hoop = gimbal(start.rotation)[i], bead = times(project(around(hoop, start.rotation[i])), ring);
    const at = [bead[0] + dx * 24, bead[1] + dy * 24], before = config.rotation[i];
    let best = before, least = Infinity;
    for (let degrees = -180; degrees < 180; degrees++) {
      const [x, y] = times(project(around(hoop, degrees)), ring), angle = wound(degrees, before);
      const distance = Math.hypot(x - at[0], y - at[1]) + 0.04 * Math.abs(angle - before);
      if (distance < least) [best, least] = [angle, distance];
    }
    return { rotation: start.rotation.map((n, j) => j === i ? snap(best, shift ? 15 : 1) : n) };
  };
});

function slide(axes, size, side, tall = side) {
  const [a, b] = axes.map(i => project([0, 1, 2].map(j => i === j ? 1 : 0))), area = a[0] * b[1] - a[1] * b[0];
  return ({ start, shift, dx, dy }) => {
    const x = dx * side / square * size, y = dy * tall / square * size;
    const by = [(x * b[1] - y * b[0]) / area, (y * a[0] - x * a[1]) / area];
    const position = [...start.position];
    axes.forEach((i, j) => {
      const pin = clamp(position[i] + start.pivot[i] + by[j], reach[i] * size);
      position[i] = snap(pin - start.pivot[i], shift ? size : size / 20);
    });
    return { position, square: size };
  };
}
for (const size of sizes) {
  parts["floor " + size] = slide([0, 2], size, width - 6, height - 6);
  parts["lift " + size] = slide([0, 1], size, 26);
  parts["push " + size] = slide([0, 2], size, 24);
}
export const actions = drags(parts);

export function stage({ position, rotation, scale, pivot, space, connected, square: chosen, parent, whole: held, result }) {
  const present = [position, rotation, scale, pivot].every(value => value !== null);
  const size = present ? sizeFor({ position, pivot, square: chosen }, reach) : chosen;
  const steps = neighbors(size, next => !present || sizeFor({ position, pivot, square: next }, reach) === next);
  const hub = present && position.map((n, i) => (n + pivot[i]) / size);
  const offset = present ? project(hub).map((v, i) => clamp(v * square, i ? 29 : 56) - v * square) : [0, 0];
  const px = v => project(v).map((n, i) => middle[i] + offset[i] + n * square);
  const colors = instruments.axisInk;
  const local = connected.includes("parent") && space === "Local";

  const room = instruments.face(width, height, p => {
    const { path, line } = p;
    p.opening(0, 0, width, height, { fill: "#f7f3e4" });
    let floor = "";
    for (let i = -4; i <= 4; i++) {
      if (i) floor += `M${point(px([i, 0, -4]))}L${point(px([i, 0, 4]))}M${point(px([-4, 0, i]))}L${point(px([4, 0, i]))}`;
    }
    path(floor, "#b9d3cf", 0.9);
    [[4, 0, 0], [0, 3.6, 0], [0, 0, 4]].forEach((end, i) => {
      line(...px(i === 1 ? [0, 0, 0] : times(end, -1)), ...px(end), colors[i] + "80", 1.2);
    });
  });

  const frame = instruments.face(width, tall, p => {
    const { draw, line, text } = p, rose = [22, height - 22];
    const axes = !local ? [[1, 0, 0], [0, 1, 0], [0, 0, 1]] : parent ? ["x", "y", "z"].map(key => transforms.solid(parent)[key]) : [];
    axes.forEach((axis, i) => {
      const length = Math.hypot(...axis);
      if (!length) return;
      const [x, y] = times(project(axis), 13 / length);
      line(...rose, rose[0] + x, rose[1] + y, colors[i], 2);
      draw.circle(rose[0] + x, rose[1] + y, 2, { fill: colors[i] });
    });
    text(42, height - 15, local ? "Parent axes" : "World axes", "#5d6a6c", 12, "start");
    zoomKeys.paint(p, ...plate, steps);
    whole(p, windows[0], held, true);
    coordinates(p, windows[1], result, 3);
  });

  const inside = () => gp.div().absolute().left(3).top(3).size(width - 6, height - 6).overflowHidden();
  const board = gp.div().sizeFull().relative().child(room.absolute().left(0).top(0).size(width, height));
  if (present) {
    const [x, y] = px(hub), foot = px([hub[0], 0, hub[2]]);
    const hoops = gimbal(rotation), turns = [0, 1, 2].map(i => loose(connected, i));
    const beads = hoops.map((hoop, i) => add([x, y], project(around(hoop, rotation[i])), ring));
    const [slides, lifts, sinks] = [0, 1, 2].map(i => axisFree(connected, "position", i));

    const uniform = typeof scale === "number" ? [scale, scale, scale] : scale, k = shrink(uniform, largest);
    const basis = transforms.from({ rotation });
    const turned = transforms.from({ rotation, scale: uniform.map(n => n * k) });
    const at = v => px(add(hub, transforms.direction(turned, v.map((n, i) => n - pivot[i] / size))));
    const tags = [];
    for (const [axis, key] of ["x", "y", "z"].entries()) {
      const ray = project(basis[key]), length = Math.hypot(...ray);
      if (length < 0.2) continue;
      const tip = at([0, 1, 2].map(j => j === axis ? 1 : 0));
      const center = [0, 18, -18, 36, -36].map(offset => {
        const [u, v] = add(add([x, y], ray, 94 / length), [-ray[1], ray[0]], offset / length);
        return [Math.max(21, Math.min(width - 21, u)), Math.max(13, Math.min(height - 36, v))];
      }).find(([u, v]) => ![...beads, foot, ...tags.map(t => t.center)].some(([a, b]) =>
        Math.abs(u - a) < 37 && Math.abs(v - b) < 21));
      if (!center) continue;
      tags.push({ axis, tip, center, lever: times(ray, 1 / (square * k * length ** 2)) });
    }
    const hang = p => {
      const { draw, path, line } = p, { linear } = gp;
      path(`M${point(foot)}L${point([x, y])}`, "#0c1517", 4.5);
      path(`M${point(foot)}L${point([x, y])}`, "#b1c4c4", 2);

      const hoop = (i, near) => {
        let d = "", open = false;
        for (let a = 0; a <= 360; a += 6) {
          const v = around(hoops[i], a), shown = dot(toward, v) >= -0.001 === near;
          if (shown) d += (open ? "L" : "M") + point(add([x, y], project(v), ring));
          open = shown;
        }
        path(d, colors[i] + (near ? "de" : "55"), near ? 2 : 1.4);
      };
      [2, 1, 0].forEach(i => hoop(i, false));

      for (let i = 0; i < 3; i++) for (const sign of [-1, 1]) {
        const corner = (m, n) => { const v = [0, 0, 0]; v[i] = sign; v[(i + 1) % 3] = m; v[(i + 2) % 3] = n; return v; };
        const normal = transforms.normal(turned, corner(0, 0));
        if (dot(toward, normal) <= 1e-6) continue;
        const outline = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)].map(v => point(at(v))).join("L");
        draw.path("M" + outline + "Z", {
          fill: instruments.tint("#d98d25", 0.35 * normal[1] - 0.3 * (1 - normal[2])), stroke: "#845520", strokeWidth: 1, round: true,
        });
      }
      [[1, 0, 0], [0, 1, 0], [0, 0, 1]].forEach((axis, i) => {
        const from = at([0, 0, 0]), to = at(times(axis, 1.4));
        if (Math.hypot(to[0] - from[0], to[1] - from[1]) < 1) return;
        line(...from, ...to, "#0c1517b0", 4.5);
        line(...from, ...to, beam[i], 2.4);
      });
      [2, 1, 0].forEach(i => hoop(i, true));

      for (const { axis, tip, center: [cx, cy] } of tags) {
        line(...tip, cx, cy, colors[axis] + "90", 1);
        draw.rect(cx - 17, cy - 9, 34, 18, { radius: 3, fill: "#fffdf2", stroke: colors[axis] });
        p.number(uniform[axis], { x: cx - 15, y: cy, width: 30, color: colors[axis], align: "center", size: 12, slots: 1, compact: true, digits: 4 });
      }
      const bead = ([cx, cy], r, color, on) => {
        draw.circle(cx, cy, r + 1.4, { fill: "#0c1517" });
        draw.circle(cx, cy, r, { fill: on ? linear(instruments.tint(color, 0.45), color) : linear("#dfe4e5", "#8d999c") });
      };
      beads.forEach((at, i) => bead(at, 5.6, beam[i], turns[i]));
      bead(foot, 4.6, "#b7c1c3", slides || sinks);
      p.disc(x, y, 6.5, slides || lifts ? "brass" : "steel");
    };
    const grips = inside(), handle = ([cx, cy], side, cursor, action) => {
      const grip = gp.div().absolute().left(cx - 3 - side / 2).top(cy - 3 - side / 2).size(side);
      grips.child(action ? grip.cursor(cursor).onDrag(ui.action(action)) : hold(grip, "rotation"));
    };
    if (slides || sinks) grips.child(gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("floor " + size)));
    if (free(connected, "scale")) for (const { axis, center: [cx, cy], lever } of tags) {
      grips.child(gp.div().absolute().left(cx - 20).top(cy - 13).size(34, 20).cursor("grab")
        .onDrag(ui.action("resize", { axis, lever })));
    }
    if (slides || sinks) handle(foot, 24, "grab", "push " + size);
    beads.forEach((at, i) => handle(at, 24, "grab", turns[i] && ["tilt", "swivel", "roll"][i]));
    if (slides || lifts) handle([x, y], 26, "grab", "lift " + size);
    board.child(inside().child(instruments.face(width, height, hang).absolute().left(-3).top(-3).size(width, height)));
    board.child(frame.absolute().inset(0)).child(grips);
  } else board.child(frame.absolute().inset(0));
  zoomKeys.mount(board, ...plate, steps);
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at: (windows[0] + windowHeight / 2) / tall }),
    { output: "position", at: (windows[1] + windowHeight / 2) / tall });
}
