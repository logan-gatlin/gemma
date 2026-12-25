import { array, choice, color, gp, input, instruments, literal, number, numbered, plural, role, ui, union, variadic, vector } from "@gemma/core";
import { board, clip, glass, picture, rescale, slats, squareRule, view } from "./board.js";
import { bounds, caps, drawing, joins, recall } from "./drawing.js";
import { drop, places, rgba } from "./gradient.js";
import { path } from "./knots.js";
import { ellipse } from "./outlines.js";

const { abs, hypot, max, round } = Math;
const sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const example = { contours: [ellipse({ width: 440, height: 440 })] };
const parts = n => round(1000 * n) / 1000;

const closed = path => path?.contours.some(contour => contour.closed && contour.knots.length > 1) ?? false;

function rod(config, path) {
  const [left, bottom, right, top] = recall(path)("box", bounds), [x0, y0, x1, y1] = config[config.gradient.toLowerCase()];
  const half = [(right - left) / 2, (top - bottom) / 2];
  const place = (x, y) => [left + half[0] * (1 + x), bottom + half[1] * (1 + y)];
  return { half, from: place(x0, y0), to: place(x1, y1) };
}

function painted(path, config, values) {
  const layer = { path }, used = numbered(values, "fill").filter(name => values[name] !== null), { stroke, width, dash, dashOffset: offset } = values;
  if (used.length > 1 && closed(path)) {
    const { from, to } = rod(config, path), at = places(config.stops, used);
    layer.fill = { gradient: config.gradient, from, to, stops: used.map((name, i) => [at[i], ...rgba(values[name])]) };
  } else if (used.length && closed(path)) layer.fill = rgba(values[used[0]]);
  if (width > 0 && ![stroke, dash, offset].includes(null)) layer.stroke = {
    paint: rgba(stroke), width, offset, dash: dash[1] > 0 ? dash.map(n => max(0, n)) : [], cap: config.cap, join: config.join,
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
    fill: role("optional", variadic(color(), { items: "fill", min: 0 })),
    stroke: input(color(), [0, 0, 0]),
    width: input(number(), 8),
    dash: input(vector(2), [0, 0]),
    dashOffset: input(number(), 0),
  },
  outputs: { drawing: drawing() },
  config: {
    fill: [], gradient: "Linear", linear: [-1, 0, 1, 0], radial: [0, 0, 1, 0], stops: {},
    cap: "Flat", join: "Sharp", square: 100,
  },
  view: ["square"],
  validate: {
    fill: array(union(color(), literal(null))), gradient: choice("Linear", "Radial"), linear: vector(4), radial: vector(4),
    stops: stops => !!stops && Object.values(stops).every(n => n >= 0 && n <= 1),
    cap: choice(...caps), join: choice(...joins), square: squareRule,
  },
  pixels: false,
  execute({ inputs, config }) {
    const { path } = inputs;
    return path && { drawing: painted(path, config, inputs) };
  },
  actions: {
    rescale,
    grade({ start, inputs, connected, from: hand, dx, dy, moved }) {
      const used = numbered(inputs, "fill").filter(name => inputs[name] !== null), path = connected.includes("path") ? inputs.path : example;
      if (used.length < 2 || !closed(path)) return {};
      const { from, to, half } = rod(start, path), { at, scale } = view({ ...sheet, square: start.square });
      const [a, b] = [at(from), at(to)], along = [b[0] - a[0], b[1] - a[1]], long = hypot(...along);
      const stops = places(start.stops, used), last = used.length - 1;
      let stack = [], near = 12;
      stops.forEach((t, i) => {
        const distance = hypot(a[0] + along[0] * t - hand.x, a[1] + along[1] * t - hand.y);
        if (distance < near) near = distance, stack = [i];
        else if (stack.length && (!long || t === stops[stack[0]])) stack.push(i);
      });
      if (!stack.length || !dx && !dy) return {};
      const forward = dx * along[0] + dy * along[1], held = choose(stack, last, forward, dx * along[1] - dy * along[0]);
      if (held > 0 && held < last) {
        const place = long ? moved(stops[held], forward / long, 1 / long, { min: stops[held - 1], max: stops[held + 1] }) : stops[held];
        return { stops: { ...start.stops, [used[held]]: place } };
      }
      const line = start.gradient.toLowerCase(), ends = [...start[line]], k = held ? 2 : 0;
      [dx, -dy].forEach((way, axis) => {
        const reach = half[axis] * scale;
        if (!reach) return;
        const by = moved(ends[k + axis], way, 1 / reach, { stops: [-1, 0, 1] }) - ends[k + axis];
        ends[k + axis] += by;
        if (!held && line === "radial") ends[2 + axis] += by;
      });
      return { [line]: ends.map(parts) };
    },
  },
  display(context) {
    const { config, ports } = context, preview = !ports.path.connected, path = preview ? example : ports.path.value, names = numbered(ports, "fill");
    const size = { ...sheet, square: config.square }, { at, scale } = view(size);
    const colors = names.map(name => ports[name].value && rgba(ports[name].value)), used = names.filter((_, i) => colors[i]);
    const values = Object.fromEntries([...names, "stroke", "width", "dash", "dashOffset"].map(key => [key, ports[key].value]));
    const result = preview ? painted(path, config, values) : context.output("drawing");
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
      if (preview) p.veil({ ground: "#e2e6e7" });
      if (!graded) return;
      const [a, b] = ends, radius = hypot(b[0] - a[0], b[1] - a[1]);
      if (config.gradient === "Radial" && max(abs(a[0]), abs(a[1]), radius) < 1e5) p.draw.circle(...a, radius, { stroke: "#1a202390", strokeWidth: 1 });
      for (const [[x0, y0], [x1, y1]] of clip([a, b], sheet)) p.rod(x0, y0, x1, y1, 3.4);
      for (const { place, color, end } of [...beads].sort((a, b) => a.end - b.end)) drop(p, place, color, end ? 7.5 : 6);
    }, graded ? [
      gp.div().absolute().left(0).top(0).size(sheet.width, sheet.height).overflowHidden().onDrag(ui.action("grade"))
        .children(beads.map(({ place: [x, y] }) => gp.div().absolute().left(x - 9).top(y - 9).size(18).cursor("grab"))),
    ] : []);

    return [ui.row([
      ui.column([
        ui.ports(ui.readout(preview || !path ? null : path.contours.length === 1 ? open ? "Open" : "Closed" : plural(path.contours.length, "contour")), { input: "path" }),
        instruments.colorList(context, "fill", { cover: color => open && color && slats() }),
        ui.ports(instruments.colorField(context, "stroke"), { input: "stroke" }),
        ui.number("width", { min: 0, step: 1 }),
        ui.vector("dash", ["Length", "Gap"], { min: 0, step: 1 }),
        ui.number("dashOffset", { step: 5 }),
      ]),
      ui.column([
        ui.ports(face, { output: "drawing" }),
        ui.select("gradient", { options: ["Linear", "Radial"], label: "Gradient" }),
        ui.select("cap", { options: caps, label: "Ends" }),
        ui.select("join", { options: joins, label: "Corners" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
