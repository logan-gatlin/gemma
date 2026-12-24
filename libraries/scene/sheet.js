import { gp, instruments, ui } from "@gemma/core";
import {
  clamp, coordinates, drags, free, hold, mark, neighbors, point, shrink, sizeFor, sizes, snap, tidy, windowHeight, wound, zoomKeys,
} from "./table.js";

const square = 24, width = 270, height = 286, top = 20, left = 32;
const middle = [(left + width) / 2, (top + height) / 2], reach = [4, 3.5];
const wheel = 63, plate = [width - 58, height - 32], largest = 2.5;

const heading = degrees => [Math.cos(degrees * Math.PI / 180), -Math.sin(degrees * Math.PI / 180)];
const travel = ({ dx, dy }, w, h) => [dx * w, -dy * h];

const parts = {
  measure({ start, dx, dy, data: { i, axis, unit } }) {
    const scale = [...start.scale];
    scale[i] = snap(scale[i] + (dx * 30 * axis[0] + dy * 18 * axis[1]) / unit, 0.01);
    return { scale };
  },
  dial: event => turning(event, 0, 36, 18),
  turn: event => turning(event, 0),
  swing: event => turning(event, 180),
  stretch({ config, start, shift, connected, ...event }) {
    const [across, up] = travel(event, 16, 16), angle = start.rotation * Math.PI / 180;
    const c = Math.cos(angle), s = Math.sin(angle), size = sizeFor(start, reach);
    const pull = [across * c + up * s, up * c - across * s];
    const unit = square * shrink(start.scale, largest), arm = start.pivot.map(v => 1 - v / size);
    const scale = start.scale.map((n, i) => {
      const lever = Math.abs(arm[i]) < 0.25 ? (arm[i] < 0 ? -0.25 : 0.25) : arm[i];
      return n + pull[i] / unit / lever;
    });
    if (!shift) return { scale: scale.map(n => snap(n, 0.01)) };
    const i = Math.abs(start.scale[0]) >= Math.abs(start.scale[1]) ? 0 : 1;
    if (!start.scale[i]) return { scale: scale.map(() => snap(scale[i], 0.01)) };
    return { scale: start.scale.map(n => snap(n * scale[i] / start.scale[i], 0.01)) };
  },
};

function turning({ config, start, shift, ...event }, offset, w = 22, h = 22) {
  const [across, up] = travel(event, w, h), [x, y] = heading(start.rotation + offset);
  const degrees = Math.atan2(-y * wheel + up, x * wheel + across) * 180 / Math.PI - offset;
  return { rotation: snap(wound(degrees, config.rotation), shift ? 15 : 1) };
}

for (const size of sizes) {
  const slide = (axes, w, h) => ({ start, shift, ...event }) => {
    const moved = travel(event, w, h);
    const position = start.position.map((n, i) => {
      if (!axes.includes(i) || !moved[i]) return n;
      const limit = reach[i] * size, pin = clamp(n + start.pivot[i] + moved[i] / square * size, limit);
      return snap(pin - start.pivot[i], shift ? size : size / 20);
    });
    return { position, square: size };
  };
  parts["slide " + size] = slide([0, 1], width, height);
  parts["across " + size] = slide([0], 22, 20);
  parts["up " + size] = slide([1], 24, 22);
  parts["pin " + size] = ({ start, shift, connected, ...event }) => {
    const moved = travel(event, 20, 20);
    const by = moved.map((n, i) => {
      if (!n) return 0;
      const at = start.position[i] + start.pivot[i], limit = reach[i] * size;
      return snap(clamp(at + n / square * size, limit) - at, shift ? size : size / 20);
    });
    const angle = start.rotation * Math.PI / 180, c = Math.cos(angle), s = Math.sin(angle);
    const held = ["position", "rotation", "scale"].every(key => free(connected, key)) && start.scale.every(Boolean);
    if (!held) return { pivot: start.pivot.map((n, i) => tidy(n + by[i])), square: size };
    const shifted = [(by[0] * c + by[1] * s) / start.scale[0], (by[1] * c - by[0] * s) / start.scale[1]];
    const fine = size / 1e6, pivot = start.pivot.map((n, i) => snap(n + shifted[i], fine));
    return { pivot, position: start.position.map((n, i) => snap(n + by[i] - (pivot[i] - start.pivot[i]), fine)), square: size };
  };
}
export const actions = drags(parts);

export function sheet({ position, rotation, scale, pivot, space, connected, square: chosen, parent, result, count }) {
  const present = [position, rotation, scale, pivot].every(value => value !== null);
  const uniform = typeof scale === "number" ? [scale, scale] : scale;
  const size = present ? sizeFor({ position, pivot, square: chosen }, reach) : chosen;
  const origin = middle.map((n, i) => {
    if (!present) return n;
    const shift = (position[i] + pivot[i]) / size * square * (i ? -1 : 1);
    return n + clamp(shift, i ? 59 : 45) - shift;
  });
  const px = ([x, y]) => [origin[0] + x / size * square, origin[1] - y / size * square];
  const { axisInk } = instruments, { linear } = gp;
  const locked = Object.fromEntries(["position", "rotation", "scale", "pivot"].map(key => [key, !free(connected, key)]));
  const hub = present ? px(position.map((n, i) => n + pivot[i])) : null;
  const [ux, uy] = present ? heading(rotation) : [1, 0];
  const k = present ? shrink(uniform, largest) * square : square;
  const card = ([x, y]) => {
    const a = (x - pivot[0] / size) * uniform[0] * k, b = (y - pivot[1] / size) * uniform[1] * k;
    return [hub[0] + a * ux + b * uy, hub[1] + a * uy - b * ux];
  };

  const angleTag = present && [
    Math.min(width - 20, Math.max(left + 20, hub[0] + ux * (wheel + 9))),
    hub[1] + uy * wheel + (uy > 0 ? 17 : -17),
  ];
  const dimensions = present && [[0, -1], [-1, 0]].map((edge, i) => {
    const sign = Math.sign(uniform[1 - i]) || 1;
    const outward = i ? [-ux * sign, -uy * sign] : [-uy * sign, ux * sign];
    const center = card(edge).map((n, j) => n + outward[j] * 18);
    return { center, outward };
  });

  function hang(p) {
    const { draw, path, line } = p, [x, y] = hub;
    draw.circle(x, y, wheel, { stroke: "#ffffff90", strokeWidth: 9 });
    draw.circle(x, y, wheel + 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    draw.circle(x, y, wheel - 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    let marks = "";
    for (let i = 0; i < 24; i++) {
      const [c, s] = heading(i * 15), from = wheel - 4.5, to = from + (i % 6 ? 3 : 9);
      marks += `M${point([x + c * from, y + s * from])}L${point([x + c * to, y + s * to])}`;
    }
    path(marks, "#4d585c", 1);
    p.rod(x, top, x, y, 3.4, "steel");
    p.rod(left, y, x, y, 3.4, "steel");

    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(card);
    const outline = "M" + corners.map(point).join("L") + "Z";
    draw.path(outline, { fill: "#e79a2a6e", stroke: "#8a5a14", strokeWidth: 1.4, round: true });
    const origin = card([0, 0]);
    [[1, 0], [0, 1]].forEach((axis, i) => {
      const tip = card(axis), dx = tip[0] - origin[0], dy = tip[1] - origin[1], length = Math.hypot(dx, dy);
      if (length < 1) return;
      const [a, b] = [dx / length, dy / length], head = Math.min(7, length);
      line(...origin, tip[0] - a * head * 0.7, tip[1] - b * head * 0.7, axisInk[i], 2.4);
      const base = [tip[0] - a * head, tip[1] - b * head], w = head * 0.55;
      draw.path(`M${point(tip)}L${point([base[0] - b * w, base[1] + a * w])}L${point([base[0] + b * w, base[1] - a * w])}Z`, { fill: axisInk[i] });
    });

    for (const [i, a, b] of [[0, [-1, -1], [1, -1]], [1, [-1, -1], [-1, 1]]]) {
      const { center, outward } = dimensions[i];
      const edge = [card(a), card(b)].map(([cx, cy]) => [cx + outward[0] * 9, cy + outward[1] * 9]);
      line(...edge[0], ...edge[1], axisInk[i], 1);
      for (const [cx, cy] of edge) line(cx - outward[0] * 4, cy - outward[1] * 4, cx + outward[0] * 4, cy + outward[1] * 4, axisInk[i], 1.2);
      if (Math.hypot(center[0] - x, center[1] - y) > 16) {
        draw.rect(center[0] - 14, center[1] - 7, 28, 14, { radius: 3, fill: "#fffdf3ed" });
        p.number(uniform[i], { x: center[0] - 13, y: center[1], width: 26, align: "center", size: 11, slots: 1, digits: 3, compact: true, color: axisInk[i] });
      }
    }
    const grip = (sx, sy, red) => {
      draw.circle(x + sx * wheel, y + sy * wheel, 6.6, { fill: "#20272a", shadow: p.cast(1.2) });
      draw.circle(x + sx * wheel, y + sy * wheel, 5.6, {
        fill: locked.rotation ? linear("#e0e5e7", "#a8b4b7") : red ? linear("#ff7658", "#bf2c1c") : linear("#fffef8", "#cdcdc5"),
      });
    };
    grip(-ux, -uy, false);
    grip(ux, uy, true);
    const [ax, ay] = angleTag;
    draw.rect(ax - 18, ay - 9, 36, 18, { radius: 4, fill: "#fffdf2", stroke: "#8b8d81" });
    p.number(rotation, { x: ax - 16, y: ay, width: 32, size: 11, slots: 1, digits: 4, compact: true, unit: "°", color: "#98351e", unitColor: "#98351e" });

    if (!locked.scale) {
      const [cx, cy] = card([1, 1]);
      draw.rect(cx - 5, cy - 5, 10, 10, { radius: 2, fill: "#20272a", shadow: p.cast(1) });
      draw.rect(cx - 4, cy - 4, 8, 8, { radius: 1.4, fill: linear("#fffef8", "#cdcdc5") });
    }
    p.disc(x, y, 7, locked.pivot ? "steel" : "brass");
    draw.circle(x, y, 1.8, { fill: "#20272a" });
  }

  const steps = neighbors(size, next => !present || sizeFor({ position, pivot, square: next }, reach) === next);
  const paper = instruments.face(width, height, p => {
    const { draw, path, line, text } = p;
    p.opening(0, 0, width, height, { fill: "#f7f3e4" });
    draw.rect(left, top, width - left - 1, height - top - 1, { fill: "#f7f3e4" });
    let fine = "", axes = `M${origin[0]} ${top}V${height - 1}M${left} ${origin[1]}H${width - 1}`;
    for (let i = -10; i <= 10; i++) {
      if (!i) continue;
      const x = origin[0] + i * square, y = origin[1] + i * square;
      if (x > left && x < width - 1) fine += `M${x} ${top}V${height - 1}`;
      if (y > top && y < height - 1) fine += `M${left} ${y}H${width - 1}`;
    }
    path(fine, "#b9d3cf", 0.8);
    path(axes, "#6f9a96", 1.1);
    const local = connected.includes("parent") && space === "Local";
    const across = local ? parent?.x : [1, 0], upward = local ? parent?.y : [0, 1], rose = [left + 17, height - 17];
    [across, upward].forEach((axis, i) => {
      const length = axis ? Math.hypot(...axis) : 0;
      if (!length) return;
      const end = [rose[0] + axis[0] / length * 11, rose[1] - axis[1] / length * 11];
      line(...rose, ...end, axisInk[i], 2);
      draw.circle(...end, 2, { fill: axisInk[i] });
    });
    draw.circle(...rose, 1.8, { fill: "#5d6a6c" });
    text(left + 34, height - 12, local ? "Parent axes" : "World axes", "#5d6a6c", 12, "start");
  });

  const frame = instruments.face(width, height + 6 + windowHeight, p => {
    const { draw, path, line, text } = p;
    draw.rect(1, 1, width - 2, top - 1, { radius: 3, fill: linear("#f4f6f5", "#aab4b6"), shadow: p.cast(1.4) });
    draw.rect(1, top, left - 1, height - top - 1, { fill: linear("#eef1f0", "#c2cacb", 90), shadow: { x: 1.2, blur: 1.5, color: "#0b10135c" } });
    let ticks = "";
    for (let i = -10; i <= 10; i++) {
      const x = origin[0] + i * square, y = origin[1] - i * square, even = i % 2 === 0;
      if (x > left + 6 && x < width - 6) {
        ticks += `M${x} ${top}v${even ? -4 : -3}`;
        if (even && Math.abs(x - (hub?.[0] ?? 0)) > 18) text(x, 13, mark(i * size), instruments.ink, 11, "middle", 38);
      }
      if (y > top + 6 && y < height - 6) {
        ticks += `M${left} ${y}h${even ? -4 : -3}`;
        if (even && Math.abs(y - (hub?.[1] ?? 0)) > 14) text(left - 6, y + 4, mark(i * size), instruments.ink, 11, "end", left - 7);
      }
    }
    path(ticks, "#424b50", 1);
    p.screw(left / 2, 11, 4);
    zoomKeys.paint(p, ...plate, steps);
    coordinates(p, height + 6, result, count);
    if (!present) return;
    const carriage = (cx, cy, i) => {
      const w = i ? 14 : 20, h = i ? 20 : 14;
      draw.rect(cx - w / 2, cy - h / 2, w, h, { radius: 3, fill: "#20272a", shadow: p.cast(1.2) });
      draw.rect(cx - w / 2 + 1, cy - h / 2 + 1, w - 2, h - 2, { radius: 2.2, fill: locked.position ? linear("#dfe4e5", "#9ba7aa") : linear("#5b6467", "#2a3033") });
      if (i) line(cx - 5, cy, cx + 5, cy, axisInk[i], 2.4);
      else line(cx, cy - 5, cx, cy + 5, axisInk[i], 2.4);
    };
    carriage(hub[0], 11, 0);
    carriage(left - 11, hub[1], 1);
  });

  const tall = height + 6 + windowHeight, at = height / 2 / tall;
  const inside = () => gp.div().absolute().left(left).top(top).size(width - left - 1, height - top - 1).overflowHidden();
  const board = gp.div().sizeFull().relative().child(paper.absolute().left(0).top(0).size(width, height));
  if (present) board.child(inside().child(instruments.face(width, height, hang).absolute().left(-left).top(-top).size(width, height)));
  board.child(frame.absolute().inset(0));
  const grips = inside(), handle = (key, x, y, w, h, cursor, action, part = grips) => {
    const grip = gp.div().absolute().size(w, h)
      .left(x - w / 2 - (part === grips ? left : 0)).top(y - h / 2 - (part === grips ? top : 0));
    part.child(locked[key] ? hold(grip, key) : grip.cursor(cursor).onDrag(ui.action(action)));
  };
  if (present) {
    const [x, y] = hub;
    if (!locked.position) handle("position", width / 2, height / 2, width, height, "grab", "slide " + size);
    if (!locked.scale) dimensions.forEach(({ center }, j) => {
      const i = j, unit = k;
      if (Math.hypot(center[0] - x, center[1] - y) <= 16) return;
      grips.child(gp.div().absolute().size(30, 18).left(center[0] - left - 15).top(center[1] - top - 9)
        .cursor("grab").onDrag(ui.action("measure", { i, axis: i ? [uy, -ux] : [ux, uy], unit })));
    });
    handle("rotation", ...angleTag, 36, 18, "grab", "dial");
    handle("rotation", x - ux * wheel, y - uy * wheel, 22, 22, "grab", "swing");
    handle("rotation", x + ux * wheel, y + uy * wheel, 22, 22, "grab", "turn");
    if (!locked.scale) handle("scale", ...card([1, 1]), 16, 16, "crosshair", "stretch");
    handle("pivot", x, y, 20, 20, "crosshair", "pin " + size);
    board.child(grips);
    if (!locked.position) {
      handle("position", x, 11, 22, 20, "ew-resize", "across " + size, board);
      handle("position", left - 12, y, 24, 22, "ns-resize", "up " + size, board);
    }
  }
  zoomKeys.mount(board, ...plate, steps);
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at }),
    { output: "position", at: (height + 6 + windowHeight / 2) / tall });
}
