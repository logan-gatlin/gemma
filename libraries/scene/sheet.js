import { clamp, gp, instruments, ui, vectors } from "@gemma/core";
import { coordinates, free, hold, mark, neighbors, shrink, sizeFor, snap, windowHeight, zoomKeys } from "./table.js";

const square = 24, width = 270, height = 254 + instruments.jack, top = 20, left = 32;
const middle = [(left + width) / 2, (top + height) / 2], reach = [4, 3.5], { minus, plus } = vectors;
const wheel = 63, plate = [width - 58, height - 32], largest = 2.5;

const heading = degrees => [Math.cos(degrees * Math.PI / 180), -Math.sin(degrees * Math.PI / 180)];

const turning = offset => ({ config, start, dx, dy, turned }) => {
  if (!dx && !dy) return {};
  const [x, y] = plus([dx, dy], heading(start.rotation + offset), wheel);
  return { rotation: turned(Math.atan2(-y, x) * 180 / Math.PI - offset, config.rotation) };
};

function swept({ start: { position, pivot }, dx, dy, data: size }) {
  const unit = size / square;
  return { unit, way: [dx, -dy].map((n, i) => {
    const at = position[i] + pivot[i], limit = reach[i] * size;
    return n && (clamp(at + n * unit, -limit, limit) - at) / unit;
  }) };
}
const slide = axes => event => {
  const { start: { position }, dx, dy, moved, data: size } = event, { unit, way } = swept(event);
  return !dx && !dy ? {} : { position: position.map((n, i) => axes.includes(i) ? moved(n, way[i], unit) : n), square: size };
};

export const actions = {
  slide: slide([0, 1]), across: slide([0]), up: slide([1]), turn: turning(0), swing: turning(180),
  measure({ start, dx, dy, moved, data: { i, axis, unit } }) {
    const scale = [...start.scale];
    scale[i] = moved(scale[i], dx * axis[0] + dy * axis[1], 1 / unit);
    return { scale };
  },
  stretch({ start: { scale }, dx, dy, moved, data: { way, far } }) {
    if (!dx && !dy) return {};
    const from = Math.abs(scale[0]) >= Math.abs(scale[1]) ? scale[0] : scale[1], to = moved(from, dx * way[0] + dy * way[1], (from || 1) / far);
    return { scale: scale.map(n => !from || n === from ? to : snap(n * to / from, 1e-6)) };
  },
  pin(event) {
    const { start: { position, rotation, scale, pivot }, connected, dx, dy, moved, data: size } = event, { unit, way } = swept(event);
    if (!dx && !dy) return {};
    if (!["position", "rotation", "scale"].every(key => free(connected, key)) || !scale.every(Boolean))
      return { pivot: pivot.map((n, i) => moved(n, way[i], unit)), square: size };
    const [c, s] = heading(-rotation), local = [way[0] * c + way[1] * s, way[1] * c - way[0] * s];
    const next = pivot.map((n, i) => moved(n, local[i], unit / scale[i])), [x, y] = next.map((n, i) => (n - pivot[i]) * scale[i]);
    const by = [x * c - y * s, x * s + y * c];
    return { pivot: next, position: position.map((n, i) => snap(n + by[i] - next[i] + pivot[i], size / 1e6)), square: size };
  },
};

export function sheet({ position, rotation, scale, pivot, connected, square: chosen, result }) {
  const present = [position, rotation, scale, pivot].every(value => value !== null);
  const uniform = typeof scale === "number" ? [scale, scale] : scale;
  const size = present ? sizeFor({ position, pivot, square: chosen }, reach) : chosen;
  const origin = middle.map((n, i) => {
    if (!present) return n;
    const shift = (position[i] + pivot[i]) / size * square * (i ? -1 : 1);
    return n + clamp(shift, i ? -59 : -45, i ? 59 : 45) - shift;
  });
  const px = ([x, y]) => [origin[0] + x / size * square, origin[1] - y / size * square];
  const { axisInk } = instruments, { linear } = gp;
  const locked = Object.fromEntries(["position", "rotation", "scale", "pivot"].map(key => [key, !free(connected, key)]));
  const hub = present ? px(plus(position, pivot)) : null;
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
    return { center: plus(card(edge), outward, 18), outward };
  });

  function hang(p) {
    const { draw, path, line } = p, [x, y] = hub;
    draw.circle(x, y, wheel, { stroke: "#ffffff90", strokeWidth: 9 });
    draw.circle(x, y, wheel + 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    draw.circle(x, y, wheel - 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    let marks = "";
    for (let i = 0; i < 24; i++) {
      const [c, s] = heading(i * 15), from = wheel - 4.5, to = from + (i % 6 ? 3 : 9);
      marks += gp.trail([[x + c * from, y + s * from], [x + c * to, y + s * to]]);
    }
    path(marks, "#4d585c", 1);
    p.rod(x, top, x, y, 3.4, "steel");
    p.rod(left, y, x, y, 3.4, "steel");

    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(card);
    const outline = gp.trail(corners, true);
    draw.path(outline, { fill: "#e79a2a6e", stroke: "#8a5a14", strokeWidth: 1.4, round: true });
    const origin = card([0, 0]);
    [[1, 0], [0, 1]].forEach((axis, i) => {
      const tip = card(axis), dx = tip[0] - origin[0], dy = tip[1] - origin[1], length = Math.hypot(dx, dy);
      if (length < 1) return;
      const [a, b] = [dx / length, dy / length], head = Math.min(7, length);
      line(...origin, tip[0] - a * head * 0.7, tip[1] - b * head * 0.7, axisInk[i], 2.4);
      const base = [tip[0] - a * head, tip[1] - b * head], w = head * 0.55;
      draw.path(gp.trail([tip, [base[0] - b * w, base[1] + a * w], [base[0] + b * w, base[1] - a * w]], true), { fill: axisInk[i] });
    });

    for (const [i, a, b] of [[0, [-1, -1], [1, -1]], [1, [-1, -1], [-1, 1]]]) {
      const { center, outward } = dimensions[i];
      const edge = [card(a), card(b)].map(([cx, cy]) => [cx + outward[0] * 9, cy + outward[1] * 9]);
      line(...edge[0], ...edge[1], axisInk[i], 1);
      for (const [cx, cy] of edge) line(cx - outward[0] * 4, cy - outward[1] * 4, cx + outward[0] * 4, cy + outward[1] * 4, axisInk[i], 1.2);
      if (Math.hypot(center[0] - x, center[1] - y) > 16) {
        draw.rect(center[0] - 14, center[1] - 7, 28, 14, { radius: 3, fill: "#fffdf3ed" });
        p.number(uniform[i], { x: center[0] - 13, y: center[1], width: 26, align: "middle", size: 11, digits: 3, color: axisInk[i] });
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
    p.number(rotation, { x: ax - 16, y: ay, width: 32, size: 11, digits: 4, unit: "°", color: "#98351e" });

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
    const { draw, path } = p;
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
    path(ticks, instruments.legend, 1);
    p.screw(left / 2, 11, 4);
    zoomKeys.paint(p, ...plate, steps);
    coordinates(p, height + 6, result, 2);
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

  const tall = height + 6 + windowHeight, at = (top + 13) / tall;
  const inside = () => gp.div().absolute().left(left).top(top).size(width - left - 1, height - top - 1).overflowHidden();
  const board = gp.div().sizeFull().relative().child(paper.absolute().left(0).top(0).size(width, height));
  if (present) board.child(inside().child(instruments.face(width, height, hang).absolute().left(-left).top(-top).size(width, height)));
  board.child(frame.absolute().inset(0));
  const grips = inside(), handle = (key, x, y, w, h, cursor, action, data, part = grips) => {
    const grip = gp.div().absolute().size(w, h)
      .left(x - w / 2 - (part === grips ? left : 0)).top(y - h / 2 - (part === grips ? top : 0));
    part.child(locked[key] ? hold(grip, key) : grip.cursor(cursor).onDrag(ui.action(action, data)));
  };
  if (present) {
    const [x, y] = hub;
    if (!locked.position) handle("position", width / 2, height / 2, width, height, "grab", "slide", size);
    if (!locked.scale) dimensions.forEach(({ center }, i) => {
      if (Math.hypot(center[0] - x, center[1] - y) > 16) handle("scale", ...center, 30, 18, "grab", "measure", { i, axis: i ? [uy, -ux] : [ux, uy], unit: k });
    });
    handle("rotation", ...angleTag, 36, 18, "grab", "turn");
    handle("rotation", x - ux * wheel, y - uy * wheel, 22, 22, "grab", "swing");
    handle("rotation", x + ux * wheel, y + uy * wheel, 22, 22, "grab", "turn");
    if (!locked.scale) {
      const corner = card([1, 1]), arm = minus(corner, hub), far = Math.hypot(...arm);
      const way = far > k / 2 ? arm : minus(corner, card([-1, -1])), long = Math.hypot(...way);
      handle("scale", ...corner, 16, 16, "crosshair", "stretch", { way: long ? way.map(n => n / long) : heading(rotation + 45), far: Math.max(far, k / 2) });
    }
    handle("pivot", x, y, 20, 20, "crosshair", "pin", size);
    board.child(grips);
    if (!locked.position) {
      handle("position", x, 11, 22, 20, "ew-resize", "across", size, board);
      handle("position", left - 12, y, 24, 22, "ns-resize", "up", size, board);
    }
  }
  zoomKeys.mount(board, ...plate, steps);
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at }),
    { output: "position", at: (height + 6 + windowHeight / 2) / tall });
}
