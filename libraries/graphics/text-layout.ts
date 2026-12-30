import { all, dense, gp, rgba, type Handler, type Size, type Vector2, type Vector4, type View, type Range, type Step, type Color } from "@gemma/core";
import { filled, plugged } from "@gemma/core/internal.ts";
import { column, field, moved, plate, row } from "@gemma/ui";
import { fitBoard, hairline, handle, paper, picture, pitch, plot, sheen, slide, toneFor, view } from "./board.ts";
import { boxOf, drawings, type Drawing } from "./drawing.ts";
import { boundedColor } from "./stops.ts";
import { type Path } from "./knots.ts";
import { assemble, compose, cut, groups, silhouette, type Rows, type Unit, type Piece } from "./pieces.ts";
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

const ruled = (layout: Layout | null, by: Unit, at: View, tone: number) => (p: Parameters<typeof paper>[0], size: Size) => {
  paper(p, size, tone);
  if (!layout) return;
  const { rows, letters, small, cap } = layout, inside = (y: number) => y > 1 && y < size.height, n = (value: number) => value.toFixed(2);
  const rule = (shift: number) => rows.map(({ y }) => at.at([0, y + shift])[1]).filter(inside).map(y => `M1 ${n(y)}H${size.width - 1}`).join("");
  const bars = groups(letters, by).map(group => {
    const last = group[group.length - 1], [x0, y] = at.at([group[0].x, last.y - 0.4 * cap]), [x1] = at.at([last.x + last.width, 0]);
    const left = max(1, x0 + 0.7), right = min(size.width - 1, x1 - 0.7);
    return right > left && inside(y) ? `M${n(left)} ${n(y)}H${n(right)}v2.4H${n(left)}Z` : "";
  }).join("");
  const blue = gp.blend("#3c8fb5", "#a9dcf0", tone), fine = rule(small) + rule(cap), base = rule(0);
  if (fine) p.draw.path(fine, { stroke: gp.fade(blue, 0.44), strokeWidth: 0.7 });
  if (base) p.draw.path(base, { stroke: gp.fade(blue, 0.82), strokeWidth: 1 });
  if (bars) p.draw.path(bars, { fill: "#6cc9a7" });
};

const recent = new WeakMap<TextLayout, Rows>();

type Row = {
  /** The text to set. */
  text: string | null;
  /** Where the text stands, in pixels right of and above the middle of the picture. */
  position: Vector2 | null;
  /** How large the letters are. */
  size: Range<0> & Step<10> | null;
  /** The step from one line to the next, where 1 is the size of the letters. */
  leading: number | null;
  /** How much room is added between letters, in thousandths of their size. */
  tracking: Step<10> | null;
  /** The color of the letters. */
  color: Color | null;
};

type Result = {
  /** The finished text. */
  drawing: Drawing | null;
  /** The outlines of the letters. */
  path: Path | null;
  /** The letters, words or lines, one by one. */
  textPieces: readonly (Piece | null)[] | null;
};

export default class TextLayout {
  static meta = {
    name: "Text Layout",
    description: "Set text in type as letters, words or lines",
    tags: ["letters", "font", "type", "typography", "title", "characters", "lines", "words", "kerning", "tracking", "leading", "glyph", "outline", "caption", "subtitles", "credits", "bold"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4 12 8.9 2.4 13.9 12M5.6 9H12.3" stroke="#a5d86e"/><path d="M2 15.6H16" stroke="#ffd27a"/>
    </svg>`,
  };
  text = "";
  position: Vector2 = [0, 0];
  size: Range<0> & Step<10> = 160;
  leading = 1.2;
  tracking: Step<10> = 0;
  color: Color = rgba(0, 0, 0);
  weight: "Regular" | "Medium" | "Bold" = "Regular";
  align: "Left" | "Center" | "Right" = "Center";
  unit: "Letters" | "Words" | "Lines" = "Letters";
  square: Range<0.000001> | null = null;

  execute(given: readonly Row[]): Result[] {
    const { align, weight, unit } = this;
    return given.map(({ text, position, size, leading, tracking, color }) => {
      const type = { text, position, size, leading, tracking, align, weight };
      if (!filled(type) || !color) return { drawing: null, path: null, textPieces: null };
      const fill = boundedColor(color), { elements, path, rows } = compose(typeset(type), unit, fill, recent.get(this));
      recent.set(this, rows);
      return { drawing: drawings.from(fill[3] && path.contours.length ? [{ path, fill }] : []), path, textPieces: elements };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<TextLayout>(), made = outputs[index];
    const { align, weight, unit } = this, { color, size } = given, position = given.position ?? [0, 0];
    const preview = !plugged("text") && !given.text, text = preview ? specimen : given.text ?? "";
    const layout = filled(given, ...measures) ? typeset({ ...given, text, align, weight }) : null;
    const sample = preview && layout && color ? cut(layout, unit, boundedColor(color)) : null;
    const result = sample ? assemble(sample) : dense(made?.drawing ?? null), lines = sample ? silhouette(sample) : dense(made?.path ?? null);
    const scaled = fitBoard(sheet, layout && lines && holding(boxOf(lines), position), this.square), at = view(scaled), tone = toneFor(result);
    const face = plot({
      ...scaled, zoomTo: value => { this.square = value; }, sheet: ruled(layout, unit, at, tone), picture: result && picture([result], sheet, at),
      lines(p) { if (result && lines) hairline(p, lines, at, sheet); },
    }, p => {
      if (!layout || size === null) return void p.show(null, 0, 0, sheet.width, sheet.height);
      if (preview) p.rect(0, 0, sheet.width, sheet.height, { fill: sheen(tone), opacity: 0.55 });
      if (layout.missing.length) p.show("No shape for " + layout.missing.join(" "), 4, sheet.height - 19, sheet.width - 8, 16,
        { radius: 2, fill: gp.fade(sheen(tone), 0.91), color: gp.blend("#77796f", "#f1ecdb", tone), size: 12 });
      const pin = (point: Vector2, onDrag: Handler, cross = false) => {
        const here = gp.within(at.at(point), sheet, 8);
        handle(p, here, { port: cross ? "position" : "size", cross, onDrag });
      };
      const [x, y] = corner(layout, align, position), length = hypot(x, y);
      if (length) pin([position[0] + x, position[1] + y], ({ dx, dy }) => ({ size: moved(size, (dx * x - dy * y) / length, size * scaled.square / pitch / length, { min: 0 }) }));
      pin(position, slide(position, scaled), true);
    });
    return plate(row(
      column(
        field("text", { rows: 4 }),
        field("position", { step: 1 }), field("size"),
        field("leading"), field("tracking"), field("color"),
      ),
      column(
        face.ports({ output: "drawing" }).ports({ output: "path" }).ports({ output: "textPieces" }),
        field("weight"), field("align"),
        field("unit", { label: "Split by" }),
      ),
    ).style({ align_items: "FlexStart" }));
  }
}
