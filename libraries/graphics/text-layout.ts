import { choice, color, input, instruments, node, number, output, string, ui, vector, type Size, type Tools, type Vector2, type Vector4, type View, setting } from "@gemma/core";
import { filled, keysOf } from "@gemma/core/internal.ts";
import { board, fitted, hairline, paper, picture, pin, pitch, slid, squareRule, view } from "./board.ts";
import { boxOf, drawing, drawings } from "./drawing.ts";
import { weights } from "./font.ts";
import { rgba } from "./stops.ts";
import { path } from "./knots.ts";
import { assemble, compose, cut, groups, pieces, silhouette, units, type Rows, type Unit } from "./pieces.ts";
import { typeset, type Align } from "./typeset.ts";

const { hypot, max, min } = Math;
const sheet = { width: 308, height: 176 }, accent = "#a5d86e";
const specimen = "Aa Bb\nCc Dd";
const measures = ["size", "leading", "tracking", "position"] as const;
type Layout = ReturnType<typeof typeset>;

function corner({ rows: [first], cap }: Layout, align: Align, [x, y]: Vector2): Vector2 {
  return [(align === "Right" ? first.left : first.right) - x, first.y + cap - y];
}

const holding = ([left, bottom, right, top]: Vector4, [x, y]: Vector2): Vector4 => [min(left, x), min(bottom, y), max(right, x), max(top, y)];

const ruled = (layout: Layout | null, by: Unit, at: View) => (p: Tools, size: Size) => {
  paper(p, size);
  if (!layout) return;
  const { rows, letters, small, cap } = layout, inside = (y: number) => y > 1 && y < size.height, n = (value: number) => value.toFixed(2);
  const rule = (shift: number) => rows.map(({ y }) => at.at([0, y + shift])[1]).filter(inside).map(y => `M1 ${n(y)}H${size.width - 1}`).join("");
  const bars = groups(letters, by).map(group => {
    const last = group[group.length - 1], [x0, y] = at.at([group[0].x, last.y - 0.4 * cap]), [x1] = at.at([last.x + last.width, 0]);
    const left = max(1, x0 + 0.7), right = min(size.width - 1, x1 - 0.7);
    return right > left && inside(y) ? `M${n(left)} ${n(y)}H${n(right)}v2.4H${n(left)}Z` : "";
  }).join("");
  const fine = rule(small) + rule(cap), base = rule(0);
  if (fine) p.path(fine, "#3c8fb570", 0.7);
  if (base) p.path(base, "#3c8fb5d0", 1);
  if (bars) p.draw.path(bars, { fill: "#6cc9a7" });
};

export default node({
  name: "Text Layout",
  description: "Set text in type as letters, words or lines",
  tags: ["letters", "font", "type", "typography", "title", "characters", "lines", "words", "kerning", "tracking", "leading", "glyph", "outline", "caption", "subtitles", "credits", "bold"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 12 8.9 2.4 13.9 12M5.6 9H12.3" stroke="#a5d86e"/><path d="M2 15.6H16" stroke="#ffd27a"/>
  </svg>`,
  types: {} as { data: { move: { readonly square: number }; resize: { readonly square: number } } },
  settings: {
    weight: setting(choice(...weights), "Regular"),
    align: setting(choice("Left", "Center", "Right"), "Center"),
    unit: setting(choice(...keysOf(units)), "Letters"),
    square: setting(number(), null, "", { check: squareRule }),
  },
  inputs: {
    text: input(string(), "", "The text to set."),
    position: input(vector(2), [0, 0], "Where the text stands, in pixels right of and above the middle of the picture."),
    size: input(number({ min: 0, step: 10 }), 160, "How large the letters are."),
    leading: input(number(), 1.2, "The step from one line to the next, where 1 is the size of the letters."),
    tracking: input(number({ step: 10 }), 0, "How much room is added between letters, in thousandths of their size."),
    color: input(color(), [0, 0, 0], "The color of the letters."),
  },
  outputs: {
    drawing: output(drawing(), "The finished text."),
    path: output(path(), "The outlines of the letters."),
    textPieces: output(pieces(), "The letters, words or lines, one by one."),
  },
  execute({ text, position, size, leading, tracking, color, align, weight, unit }, { rows: known }: { readonly rows?: Rows }) {
    const type = { text, position, size, leading, tracking };
    if (!filled(type) || !color) return null;
    const fill = rgba(color), { elements, path, rows } = compose(typeset({ ...type, align, weight }), unit, fill, known);
    return { drawing: drawings.from(fill[3] && path.contours.length ? [{ path, fill }] : []), path, textPieces: elements, rows };
  },
  actions: {
    move: slid(sheet),
    resize({ start, connected, dx, dy, moved, data: { square } }) {
      if (!filled(start, ...measures)) return {};
      const { size, position, align } = start, text = start.text || (connected.includes("text") ? "" : specimen);
      const [x, y] = corner(typeset({ ...start, text }), align, position), length = hypot(x, y);
      return length && (dx || dy) ? { size: moved(size, (dx * x - dy * y) / length, size * square / pitch / length, { min: 0 }) } : {};
    },
  },
  display(context) {
    const { config, ports } = context, { align, weight, unit } = config;
    const values = instruments.samples(context, measures), position = values.position ?? [0, 0];
    const free = (key: keyof typeof ports) => !ports[key].connected, pins: { readonly place: Vector2; readonly action: string; readonly locked: boolean; readonly cross?: boolean }[] = [];
    const own = instruments.sample(context, "text") ?? "", preview = free("text") && !own, text = preview ? specimen : own;
    const tone = instruments.sample(context, "color"), ink = tone && rgba(tone);
    const layout = filled(values) ? typeset({ ...values, text, align, weight }) : null;
    const sample = preview && layout && ink ? cut(layout, unit, ink) : null;
    const result = sample ? assemble(sample) : context.outputs.drawing, lines = sample ? silhouette(sample) : context.outputs.path;
    const box = layout && lines && holding(boxOf(lines), position);
    const scaled = { ...sheet, ...fitted(context, box, sheet) }, at = view(scaled);
    if (layout) {
      const [x, y] = corner(layout, align, position);
      pins.push({ place: [position[0] + x, position[1] + y], action: "resize", locked: !free("size") },
        { place: position, action: "move", locked: !free("position"), cross: true });
    }
    const shown = pins.map(({ place, ...pin }) => ({ ...pin, at: at.at(place) }))
      .filter(({ at: [x, y] }) => x > -6 && x < sheet.width + 6 && y > -6 && y < sheet.height + 6);
    const face = board({ ...scaled, note: !layout && "—", sheet: ruled(layout, unit, at), picture: result && picture([result], sheet, at) }, p => {
      if (result && lines) hairline(p, lines, at, sheet);
      if (preview) p.veil({ ground: instruments.paper });
      if (layout && layout.missing.length) notice(p, "No shape for " + layout.missing.join(" "));
      for (const { at, ...options } of shown) pin(p, at, options);
    }, shown.map(({ at, action, locked }) => instruments.grip(at, !locked && action, { square: scaled.square })));
    const middle = sheet.height / 2;
    return [ui.row([
      ui.column([
        ui.textLine("text"),
        ui.vector("position", ["X", "Y"], { step: 1 }),
        ui.number("size"),
        ui.number("leading"),
        ui.number("tracking"),
        ui.ports(instruments.colorField(context, "color"), { input: "color" }),
      ]),
      ui.column([
        instruments.mount(face, {}, { drawing: middle - instruments.jack, path: middle, textPieces: middle + instruments.jack }),
        ui.select("weight", { label: "Weight" }),
        ui.select("align", { label: "Align" }),
        ui.select("unit", { label: "Split by" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
});

function notice({ draw, text }: Tools, message: string) {
  const y = sheet.height - 19;
  draw.rect(4, y, sheet.width - 8, 16, { radius: 2, fill: "#f7f3e4e8" });
  text(message, sheet.width / 2, y + 12, "#77796f", 12, "middle", sheet.width - 20, false);
}
