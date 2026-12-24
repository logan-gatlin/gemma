import { choice, color, input, instruments, number, role, string, ui, vector } from "@gemma/core";
import { board, grip, hairline, paper, picture, pin, rescale, settle, squareRule, strip, view } from "./board.js";
import { drawing } from "./drawing.js";
import { weights } from "./font.js";
import { path } from "./knots.js";
import { assemble, cut, groups, pieces, silhouette, tidied, units } from "./pieces.js";
import { typeset } from "./typeset.js";

const { hypot, max, min } = Math;
const sheet = { width: 308, height: 176 }, accent = "#a5d86e";
const black = [0, 0, 0, 1];
const rgba = ([r, g, b, a = 1]) => [r, g, b, a].map(n => max(0, min(1, n)));
const specimen = "Aa Bb\nCc Dd";
const measures = ["size", "leading", "tracking", "position"];

function corner({ rows: [first], cap }, align, [x, y]) {
  return [(align === "Right" ? first.left : first.right) - x, first.y + cap - y];
}

function travel({ start, dx, dy, shift }) {
  const reach = 22 / view({ ...sheet, square: start.square }).scale * (shift ? 0.1 : 1);
  return [dx * reach, -dy * reach];
}

const ruled = (layout, by, at) => (p, size) => {
  paper(p, size);
  if (!layout) return;
  const { rows, letters, small, cap } = layout, inside = y => y > 1 && y < size.height, n = value => value.toFixed(2);
  const rule = shift => rows.map(({ y }) => at.at([0, y + shift])[1]).filter(inside).map(y => `M1 ${n(y)}H${size.width - 1}`).join("");
  const bars = groups(letters, by).map(group => {
    const last = group.at(-1), [x0, y] = at.at([group[0].x, last.y - 0.4 * cap]), [x1] = at.at([last.x + last.width, 0]);
    const left = max(1, x0 + 0.7), right = min(size.width - 1, x1 - 0.7);
    return right > left && inside(y) ? `M${n(left)} ${n(y)}H${n(right)}v2.4H${n(left)}Z` : "";
  }).join("");
  const fine = rule(small) + rule(cap), base = rule(0);
  if (fine) p.path(fine, "#3c8fb570", 0.7);
  if (base) p.path(base, "#3c8fb5d0", 1);
  if (bars) p.draw.path(bars, { fill: "#6cc9a7" });
};

export default {
  name: "Text Layout",
  description: "Set text in type as letters, words or lines",
  tags: ["font", "type", "typography", "title", "letters", "characters", "words", "lines", "kerning", "tracking", "leading", "glyph", "outline", "caption"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 12 8.9 2.4 13.9 12M5.6 9H12.3" stroke="#a5d86e"/><path d="M2 15.6H16" stroke="#ffd27a"/>
  </svg>`,
  inputs: {
    text: string(),
    position: input(vector(2), [0, 0]),
    size: input(number(), 160),
    leading: input(number(), 1.2),
    tracking: input(number(), 0),
    color: role("optional", color()),
  },
  outputs: { drawing: drawing(), path: path(), elements: pieces() },
  labels: { outputs: { elements: "Text pieces" } },
  config: { weight: "Regular", align: "Center", unit: "Characters", square: 100 },
  view: ["square"],
  validate: {
    weight: choice(...weights), align: choice("Left", "Center", "Right"), unit: choice(...Object.keys(units)), square: squareRule,
  },
  pixels: false,
  execute({ inputs, config: { align, weight, unit }, connected }) {
    const ink = connected.includes("color") ? inputs.color : black;
    if (ink === null || inputs.text === null || measures.some(key => inputs[key] === null)) return null;
    const fill = rgba(ink), elements = cut(typeset({ ...inputs, align, weight }), unit, fill), path = tidied(silhouette(elements));
    return { drawing: { layers: fill[3] && path.contours.length ? [{ path, fill }] : [] }, path, elements };
  },
  actions: {
    rescale,
    move(event) {
      const [x, y] = travel(event), { position, square } = event.start;
      return x || y ? { position: [position[0] + x, position[1] + y].map(n => settle(n, square, event.shift)) } : {};
    },
    resize(event) {
      const { start, inputs, shift } = event, [x, y] = travel(event), values = { ...start, ...inputs };
      if (!x && !y) return {};
      const from = corner(typeset({ ...values, text: event.connected.includes("text") ? inputs.text ?? "" : specimen }), start.align, values.position), length = hypot(...from);
      const grown = 1 + (x * from[0] + y * from[1]) / length ** 2;
      return length ? { size: max(0, settle(start.size * grown, start.square / 5, shift)) } : {};
    },
  },
  display(context) {
    const { config, ports } = context, { align, weight, unit, square } = config;
    const values = Object.fromEntries(measures.map(key => [key, instruments.sample(context, key)])), { position } = values;
    const at = view({ ...sheet, square }), free = key => !ports[key].connected, pins = [];
    const preview = free("text"), text = preview ? specimen : ports.text.value ?? "";
    const ink = free("color") ? black : ports.color.value && rgba(ports.color.value);
    const layout = !measures.some(key => values[key] === null) && typeset({ ...values, text, align, weight });
    const sample = preview && layout && ink ? cut(layout, unit, ink) : null;
    const result = sample ? assemble(sample) : context.output("drawing");
    if (layout) {
      const [x, y] = corner(layout, align, position);
      pins.push({ place: [position[0] + x, position[1] + y], action: "resize", locked: !free("size") },
        { place: position, action: "move", locked: !free("position"), cross: true });
    }
    const shown = pins.map(({ place, ...pin }) => ({ ...pin, at: at.at(place) }))
      .filter(({ at: [x, y] }) => x > -6 && x < sheet.width + 6 && y > -6 && y < sheet.height + 6);
    const face = board({ ...sheet, square, keys: "rescale", note: !layout && "—", sheet: ruled(layout, unit, at), picture: result && picture([result], sheet, at) }, p => {
      if (result) hairline(p, sample ? silhouette(sample) : context.output("path"), at, sheet);
      if (preview) p.veil({ ground: instruments.paper });
      if (layout && layout.missing.length) notice(p, "No shape for " + layout.missing.join(" "));
      for (const { at, ...options } of shown) pin(p, at, options);
    }, shown.filter(pin => !pin.locked).map(({ at, action }) => grip(at, action)));
    const measure = (key, step, options) => instruments.scaleField(context, key, { step, pitch: step, ...options });
    const middle = sheet.height / 2;
    return [ui.row([
      ui.column([
        ui.ports(ui.labelValue("", instruments.caption(ports.text.value, { letters: 15 })), { input: "text" }),
        ui.ports(ui.column([
          measure("position", 1, { label: "X", path: [0] }),
          measure("position", 1, { label: "Y", path: [1] }),
        ], { gap: "joined" }), { input: "position" }),
        ui.column([
          measure("size", 10, { min: 0 }),
          measure("leading", 0.1),
          measure("tracking", 10),
        ], { gap: "joined" }),
        ui.ports(instruments.colorField(context, "color", { color: [0, 0, 0] }), { input: "color" }),
      ]),
      ui.column([
        instruments.mount(face, {}, { drawing: middle - instruments.jack, path: middle, elements: middle + instruments.jack }),
        strip("Weight", "weight", weights),
        strip("Align", "align", ["Left", "Center", "Right"]),
        strip("Split by", "unit", { Characters: "Letters", Words: "Words", Lines: "Lines" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};

function notice({ draw, text }, message) {
  const y = sheet.height - 19;
  draw.rect(4, y, sheet.width - 8, 16, { radius: 2, fill: "#f7f3e4e8" });
  text(sheet.width / 2, y + 12, message, "#77796f", 12, "middle", sheet.width - 20, false);
}
