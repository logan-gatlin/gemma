import { choice, color, input, instruments, number, output, string, ui, vector } from "@gemma/core";
import { board, hairline, paper, picture, pin, pitch, rescale, squareRule, view } from "./board.js";
import { drawing, memo } from "./drawing.js";
import { weights } from "./font.js";
import { rgba } from "./stops.js";
import { path } from "./knots.js";
import { assemble, compose, cut, groups, pieces, silhouette, units } from "./pieces.js";
import { typeset } from "./typeset.js";

const { hypot, max, min } = Math;
const sheet = { width: 308, height: 176 }, accent = "#a5d86e";
const specimen = "Aa Bb\nCc Dd";
const measures = ["size", "leading", "tracking", "position"];

function corner({ rows: [first], cap }, align, [x, y]) {
  return [(align === "Right" ? first.left : first.right) - x, first.y + cap - y];
}

const earlier = memo(() => ({}));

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
    text: input(string(), null, "The text to set."),
    position: input(vector(2), [0, 0], "Where the text stands."),
    size: input(number(), 160, "How large the letters are."),
    leading: input(number(), 1.2, "The step from one line to the next, where 1 is the size of the letters."),
    tracking: input(number(), 0, "How much room is added between letters, in thousandths of their size."),
    color: input(color(), [0, 0, 0], "The color of the letters."),
  },
  outputs: {
    drawing: output(drawing(), "The finished text."),
    path: output(path(), "The outlines of the letters."),
    textPieces: output(pieces(), "The letters, words or lines, one by one."),
  },
  config: { weight: "Regular", align: "Center", unit: "Letters", square: 100 },
  view: ["square"],
  validate: {
    weight: choice(...weights), align: choice("Left", "Center", "Right"), unit: choice(...Object.keys(units)), square: squareRule,
  },
  pixels: false,
  execute({ inputs, config }) {
    const { align, weight, unit } = config;
    if (inputs.color === null || inputs.text === null || measures.some(key => inputs[key] === null)) return null;
    const fill = rgba(inputs.color), { elements, path } = compose(typeset({ ...inputs, align, weight }), unit, fill, earlier(config));
    return { drawing: { layers: fill[3] && path.contours.length ? [{ path, fill }] : [] }, path, textPieces: elements };
  },
  actions: {
    rescale,
    move: ({ start: { position, square }, dx, dy, moved }) => ({ position: [dx, -dy].map((way, i) => moved(position[i], way, square / pitch)) }),
    resize({ start: { align, weight, square }, inputs, connected, dx, dy, moved }) {
      const { size, position } = inputs, text = connected.includes("text") ? inputs.text ?? "" : specimen;
      const [x, y] = corner(typeset({ ...inputs, text, align, weight }), align, position), length = hypot(x, y);
      return length ? { size: moved(size, (dx * x - dy * y) / length, size * square / pitch / length, { min: 0 }) } : {};
    },
  },
  display(context) {
    const { config, ports } = context, { align, weight, unit, square } = config;
    const values = Object.fromEntries(measures.map(key => [key, instruments.sample(context, key)])), { position } = values;
    const at = view({ ...sheet, square }), free = key => !ports[key].connected, pins = [];
    const preview = free("text"), text = preview ? specimen : ports.text.value ?? "";
    const tone = instruments.sample(context, "color"), ink = tone && rgba(tone);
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
    }, shown.map(({ at, action, locked }) => instruments.grip(at, !locked && action)));
    const middle = sheet.height / 2;
    return [ui.row([
      ui.column([
        ui.readout(ui.input("text")),
        ui.vector("position", ["X", "Y"], { step: 1 }),
        ui.number("size", { min: 0, step: 10 }),
        ui.number("leading"),
        ui.number("tracking", { step: 10 }),
        ui.ports(instruments.colorField(context, "color"), { input: "color" }),
      ]),
      ui.column([
        instruments.mount(face, {}, { drawing: middle - instruments.jack, path: middle, textPieces: middle + instruments.jack }),
        ui.select("weight", { options: weights, label: "Weight" }),
        ui.select("align", { options: ["Left", "Center", "Right"], label: "Align" }),
        ui.select("unit", { options: Object.keys(units), label: "Split by" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
};

function notice({ draw, text }, message) {
  const y = sheet.height - 19;
  draw.rect(4, y, sheet.width - 8, 16, { radius: 2, fill: "#f7f3e4e8" });
  text(sheet.width / 2, y + 12, message, "#77796f", 12, "middle", sheet.width - 20, false);
}
