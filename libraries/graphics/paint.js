import { choice, color, gp, input, instruments, number, plural, role, ui, variadic, vector } from "@gemma/core";
import { board, clip, glass, picture, rescale, slats, squareRule, strip, view } from "./board.js";
import { bounds, drawing, recall } from "./drawing.js";
import { drop, places, rgba } from "./gradient.js";
import { path } from "./knots.js";
import { ellipse } from "./outlines.js";

const { abs, hypot, max, min, round } = Math;
const sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const black = [0, 0, 0, 1], example = { contours: [ellipse({ width: 440, height: 440 })] };
const parts = n => round(1000 * n) / 1000;

const closed = path => path?.contours.some(contour => contour.closed && contour.knots.length > 1) ?? false;
const fills = values => Object.keys(values).filter(name => /^fill\d+$/.test(name));

function rod(config, path) {
  const [left, bottom, right, top] = recall(path)("box", bounds), [x0, y0, x1, y1] = config[config.gradient];
  const half = [(right - left) / 2, (top - bottom) / 2];
  const place = (x, y) => [left + half[0] * (1 + x), bottom + half[1] * (1 + y)];
  return { half, from: place(x0, y0), to: place(x1, y1) };
}

function painted(path, config, values, ink) {
  const layer = { path }, used = fills(values).filter(name => values[name] !== null), { width, dash, offset } = values;
  if (used.length > 1 && closed(path)) {
    const { from, to } = rod(config, path), at = places(config.stops, used);
    layer.fill = { gradient: config.gradient, from, to, stops: used.map((name, i) => [at[i], ...rgba(values[name])]) };
  } else if (used.length && closed(path)) layer.fill = rgba(values[used[0]]);
  if (width > 0 && ![ink, dash, offset].includes(null)) layer.stroke = {
    paint: rgba(ink), width, offset, dash: dash[1] > 0 ? dash.map(n => max(0, n)) : [], cap: config.cap, join: config.join,
  };
  return { layers: [layer] };
}

function choose(stack, last, forward, aside) {
  const end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  const off = inner.length && abs(forward) > abs(aside) && (end ? forward < 0 : forward > 0);
  if (end !== undefined && !off) return end;
  return forward < 0 ? inner[0] : inner.at(-1);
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
    fill: role("optional", variadic(color())),
    stroke: role("optional", color()),
    width: input(number(), 8),
    dash: input(vector(2), [0, 0]),
    offset: input(number(), 0),
  },
  outputs: { drawing: drawing() },
  labels: { inputs: { offset: "Dash offset" } },
  config: {
    gradient: "linear", linear: [-1, 0, 1, 0], radial: [0, 0, 1, 0], stops: {},
    cap: "butt", join: "miter", square: 100,
  },
  view: ["square"],
  validate: {
    gradient: choice("linear", "radial"), linear: vector(4), radial: vector(4),
    stops: stops => !!stops && Object.values(stops).every(n => n >= 0 && n <= 1),
    cap: choice("butt", "round", "square"), join: choice("miter", "round", "bevel"), square: squareRule,
  },
  pixels: false,
  execute({ inputs, config, connected }) {
    const { path } = inputs;
    return path && { drawing: painted(path, config, inputs, connected.includes("stroke") ? inputs.stroke : black) };
  },
  actions: {
    rescale,
    grade({ start, inputs, connected, from: hand, dx, dy, shift }) {
      const used = fills(inputs).filter(name => inputs[name] !== null), path = connected.includes("path") ? inputs.path : example;
      if (used.length < 2 || !closed(path)) return {};
      const { from, to, half } = rod(start, path), { at, scale } = view({ ...sheet, square: start.square });
      const [a, b] = [at(from), at(to)], along = [b[0] - a[0], b[1] - a[1]], square = along[0] ** 2 + along[1] ** 2;
      const press = [hand.x * sheet.width, hand.y * sheet.height], stops = places(start.stops, used), last = used.length - 1;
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
    const { config, ports } = context, preview = !ports.path.connected, path = preview ? example : ports.path.value, names = fills(ports);
    const size = { ...sheet, square: config.square }, { at, scale } = view(size);
    const colors = names.map(name => ports[name].value && rgba(ports[name].value)), used = names.filter((_, i) => colors[i]);
    const ink = ports.stroke.connected ? ports.stroke.value && rgba(ports.stroke.value) : black;
    const values = Object.fromEntries([...names, "width", "dash", "offset"].map(key => [key, instruments.sample(context, key)]));
    const result = preview ? painted(path, config, values, ink) : context.output("drawing");
    const open = !!path && !closed(path), graded = used.length > 1 && closed(path);
    const beads = [];
    let ends;
    if (graded) {
      const { from, to } = rod(config, path);
      ends = [at(from), at(to)];
      const [[x0, y0], [x1, y1]] = ends;
      places(config.stops, used).forEach((t, i) => {
        const [x, y] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t];
        if (x > -10 && x < sheet.width + 10 && y > -10 && y < sheet.height + 10)
          beads.push({ place: [x, y], color: colors[names.indexOf(used[i])], end: i === 0 || i === used.length - 1 });
      });
    }
    const face = board({ ...size, keys: "rescale", note: !path && "—", sheet: glass, picture: result && picture([result], sheet, { scale }) }, p => {
      if (preview) p.veil({ ground: instruments.clear });
      if (!graded) return;
      const [a, b] = ends, radius = hypot(b[0] - a[0], b[1] - a[1]);
      if (config.gradient === "radial" && max(abs(a[0]), abs(a[1]), radius) < 1e5) p.draw.circle(...a, radius, { stroke: "#1a202390", strokeWidth: 1 });
      for (const [[x0, y0], [x1, y1]] of clip([a, b], sheet)) p.rod(x0, y0, x1, y1, 3.4);
      for (const { place, color, end } of [...beads].sort((a, b) => a.end - b.end)) drop(p, place, color, end ? 7.5 : 6);
    }, graded ? [
      gp.div().absolute().left(0).top(0).size(sheet.width, sheet.height).overflowHidden().onDrag(ui.action("grade"))
        .children(beads.map(({ place: [x, y] }) => gp.div().absolute().left(x - 9).top(y - 9).size(18).cursor("grab"))),
    ] : []);

    return [ui.row([
      ui.column([
        ui.ports(ui.labelValue("", preview || !path ? null : path.contours.length === 1 ? open ? "Open" : "Closed" : plural(path.contours.length, "contour")), { input: "path" }),
        ...names.map((name, i) => ui.ports(open && colors[i] ? ui.field(slats()) : instruments.colorField(context, name), { input: name })),
        instruments.addInput("fill"),
        ui.ports(instruments.colorField(context, "stroke", { color: [0, 0, 0] }), { input: "stroke" }),
        ui.number("width", { min: 0, step: 1 }),
        ui.ports(ui.column(["Length", "Gap"].map((label, i) => ui.number("dash", { path: [i], label, min: 0, step: 1 }))), { input: "dash" }),
        ui.number("offset", { step: 5 }),
      ]),
      ui.column([
        ui.ports(face, { output: "drawing" }),
        strip("Gradient", "gradient", { linear: "Linear", radial: "Radial" }),
        strip("Ends", "cap", { butt: "Flat", round: "Round", square: "Square" }),
        strip("Corners", "join", { miter: "Sharp", round: "Round", bevel: "Cut" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
