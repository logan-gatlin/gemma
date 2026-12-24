import { choice, gp, input, instruments, number, role, ui, union, variadic, vector } from "@gemma/core";
import { board, clip, glass, hex, pan, picture, rescale, shutter, slats, squareRule, strip, view } from "./board.js";
import { bounds, drawing, recall } from "./drawing.js";
import { path } from "./path.js";

const { abs, hypot, max, min, round } = Math;
const sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const color = union(vector(3), vector(4)), black = [0, 0, 0, 1];
const rgba = ([r, g, b, a = 1]) => [r, g, b, a].map(n => max(0, min(1, n)));
const parts = n => round(1000 * n) / 1000;

const closed = path => path?.contours.some(contour => contour.closed && contour.knots.length > 1) ?? false;
const fills = values => Object.keys(values).filter(name => /^fill\d+$/.test(name));

function rod(config, path) {
  const [left, bottom, right, top] = recall(path)("box", bounds), [x0, y0, x1, y1] = config[config.gradient];
  const half = [(right - left) / 2, (top - bottom) / 2];
  const place = (x, y) => [left + half[0] * (1 + x), bottom + half[1] * (1 + y)];
  return { half, from: place(x0, y0), to: place(x1, y1) };
}

function choose(stack, last, forward, aside) {
  const end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  const off = inner.length && abs(forward) > abs(aside) && (end ? forward < 0 : forward > 0);
  if (end !== undefined && !off) return end;
  return forward < 0 ? inner[0] : inner.at(-1);
}

function places({ stops }, names) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i === last ? 1 : i ? max(reached, stops[name] ?? i / last) : 0);
}

function drop({ draw, cast }, [x, y], [r, g, b], radius) {
  draw.circle(x, y, radius, { fill: "#0f1416", shadow: cast(1.4) });
  draw.circle(x, y, radius - 0.9, { fill: gp.linear("#8b979c", "#262e31") });
  draw.circle(x, y, radius - 2.5, { fill: hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}

export default {
  name: "Paint",
  description: "Fill and stroke a path",
  tags: ["fill", "stroke", "outline", "gradient", "color", "brush", "line", "dash", "dots", "width", "cap", "join", "style"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="M15.6 2.4 9.6 8.4" stroke="#ffd27a" stroke-width="2.2"/>
    <path d="M9.8 8.2C11.8 9.8 11 13 8.2 14.4C6 15.5 3.6 15.3 2 14.6C3.4 13.9 3.6 12.8 4 11.4C4.7 8.6 7.6 6.6 9.8 8.2Z" fill="#ff9f6b"/>
  </svg>`,
  inputs: {
    path: path(),
    fill: role("optional", variadic(color)),
    stroke: role("optional", color),
    width: input(number(), 8),
    dash: input(vector(2), [0, 0]),
    offset: input(number(), 0),
  },
  outputs: { drawing: drawing() },
  config: {
    gradient: "linear", linear: [-1, 0, 1, 0], radial: [0, 0, 1, 0], stops: {},
    cap: "butt", join: "miter", square: 100,
  },
  validate: {
    gradient: choice("linear", "radial"), linear: vector(4), radial: vector(4),
    stops: stops => !!stops && Object.values(stops).every(n => n >= 0 && n <= 1),
    cap: choice("butt", "round", "square"), join: choice("miter", "round", "bevel"), square: squareRule,
  },
  pixels: false,
  execute({ inputs, config, connected }) {
    const { path, width, dash, offset } = inputs;
    if (path === null) return null;
    const layer = { path }, used = fills(inputs).filter(name => inputs[name] !== null);
    if (used.length > 1 && closed(path)) {
      const { from, to } = rod(config, path), at = places(config, used);
      layer.fill = { gradient: config.gradient, from, to, stops: used.map((name, i) => [at[i], ...rgba(inputs[name])]) };
    } else if (used.length && closed(path)) layer.fill = rgba(inputs[used[0]]);
    const ink = connected.includes("stroke") ? inputs.stroke : black;
    if (width > 0 && ![ink, dash, offset].includes(null)) layer.stroke = {
      paint: rgba(ink), width, offset, dash: dash[1] > 0 ? dash.map(n => max(0, n)) : [], cap: config.cap, join: config.join,
    };
    return { drawing: { layers: [layer] } };
  },
  actions: {
    rescale,
    grade({ start, inputs, from: hand, dx, dy, shift }) {
      const used = fills(inputs).filter(name => inputs[name] !== null);
      if (used.length < 2 || !closed(inputs.path)) return {};
      const { from, to, half } = rod(start, inputs.path), { at, scale } = view({ ...sheet, square: start.square });
      const [a, b] = [at(from), at(to)], along = [b[0] - a[0], b[1] - a[1]], square = along[0] ** 2 + along[1] ** 2;
      const press = [hand.x * sheet.width, hand.y * sheet.height], stops = places(start, used), last = used.length - 1;
      const travel = [dx * sheet.width, dy * sheet.height].map(n => shift ? n / 10 : n);
      let stack = [], near = 12;
      stops.forEach((t, i) => {
        const distance = hypot(a[0] + along[0] * t - press[0], a[1] + along[1] * t - press[1]);
        if (distance < near) near = distance, stack = [i];
        else if (stack.length && (!square || t === stops[stack[0]])) stack.push(i);
      });
      if (!stack.length || !dx && !dy) return {};
      const forward = travel[0] * along[0] + travel[1] * along[1], aside = travel[0] * along[1] - travel[1] * along[0];
      const held = choose(stack, last, forward, aside);
      if (held > 0 && held < last) {
        const t = stops[held] + (square && forward / square);
        return { stops: { ...start.stops, [used[held]]: parts(max(stops[held - 1], min(stops[held + 1], t))) } };
      }
      const ends = [...start[start.gradient]], k = held ? 2 : 0;
      for (const axis of [0, 1]) {
        const reach = half[axis] * scale;
        if (!reach) continue;
        const value = ends[k + axis] + (axis ? -1 : 1) * travel[axis] / reach;
        const stop = shift ? undefined : [-1, 0, 1].find(n => abs(value - n) * reach < 4), moved = (stop ?? parts(value)) - ends[k + axis];
        ends[k + axis] += moved;
        if (!held && start.gradient === "radial") ends[2 + axis] += moved;
      }
      return { [start.gradient]: ends.map(parts) };
    },
  },
  display(context) {
    const { config, ports } = context, { sample } = instruments, path = ports.path.value, names = fills(ports);
    const result = context.output("drawing"), size = { ...sheet, square: config.square }, { at, scale } = view(size);
    const colors = names.map(name => ports[name].value && rgba(ports[name].value)), used = names.filter((_, i) => colors[i]);
    const ink = ports.stroke.connected ? ports.stroke.value && rgba(ports.stroke.value) : black;
    const open = !!path && !closed(path), graded = used.length > 1 && closed(path);
    const beads = [];
    let ends;
    if (graded) {
      const { from, to } = rod(config, path);
      ends = [at(from), at(to)];
      const [[x0, y0], [x1, y1]] = ends;
      places(config, used).forEach((t, i) => {
        const [x, y] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t];
        if (x > -10 && x < sheet.width + 10 && y > -10 && y < sheet.height + 10)
          beads.push({ place: [x, y], color: colors[names.indexOf(used[i])], end: i === 0 || i === used.length - 1 });
      });
    }
    const face = board({ ...size, keys: "rescale", sheet: glass, picture: result && picture([result], sheet, { scale }) }, p => {
      if (!graded) return;
      const [a, b] = ends, radius = hypot(b[0] - a[0], b[1] - a[1]);
      if (config.gradient === "radial" && max(abs(a[0]), abs(a[1]), radius) < 1e5) p.draw.circle(...a, radius, { stroke: "#1a202390", strokeWidth: 1 });
      for (const [[x0, y0], [x1, y1]] of clip([a, b], sheet)) p.rod(x0, y0, x1, y1, 3.4);
      for (const { place, color, end } of [...beads].sort((a, b) => a.end - b.end)) drop(p, place, color, end ? 7.5 : 6);
    }, graded ? [
      gp.div().absolute().left(0).top(0).size(sheet.width, sheet.height).overflowHidden().onDrag(ui.action("grade"))
        .children(beads.map(({ place: [x, y] }) => gp.div().absolute().left(x - 9).top(y - 9).size(18).cursor("grab"))),
    ] : []);

    const dash = sample(context, "dash");
    return [ui.row([
      ui.column([
        ui.ports(ui.field(gp.row().child(gp.text("Path").fontSize(13).color("#424b50"))), { input: "path" }),
        ...names.map((name, i) => ui.ports(ui.field(open && colors[i] ? slats() : pan(colors[i]),
          { label: names.length > 1 ? `Fill ${i + 1}` : "Fill" }), { input: name })),
        instruments.addInput("fill"),
        ui.ports(ui.field(pan(ink), { label: "Stroke" }), { input: "stroke" }),
        ui.number("width", { label: "Width", min: 0, step: 1 }),
        ui.ports(ui.column([ui.item("dash", { index: 0, label: "Dash" }), ui.item("dash", { index: 1, label: "Gap" })]), { input: "dash" }),
        dash && !(dash[1] > 0) ? shutter("offset", "Offset") : ui.number("offset", { label: "Offset", step: 5 }),
      ]),
      ui.column([
        ui.ports(face, { output: "drawing" }),
        graded ? strip("Fill", "gradient", { linear: "Linear", radial: "Radial" })
          : ui.fill({ width: 212, height: 34, label: "Fill" }, slats()),
        strip("Ends", "cap", { butt: "Flat", round: "Round", square: "Square" }),
        strip("Corners", "join", { miter: "Sharp", round: "Round", bevel: "Cut" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
