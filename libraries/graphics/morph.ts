import { input, node, number, output, setting, typeOf, union } from "@gemma/core";
import { column, field, plate, row } from "@gemma/ui";
import { around, blank, handle, outline, picture, plot, toneFor } from "./board.ts";
import { boxOf, drawing, type Drawing } from "./drawing.ts";
import { path, ruler, type Path } from "./knots.ts";
import { artwork, prepare, morph, type Prepared } from "./morph-paint.ts";
import { ellipse, polygon, together } from "./outlines.ts";
import { pieces } from "./pieces.ts";
import { rider, type Rail } from "./rail.ts";

const shape = union(path(), drawing(), pieces());
const painted = () => ["from", "to"].some(key => {
  const kind = typeOf(key);
  return kind?.type === "drawing" || kind?.type === "array";
});
const stone = polygon({ sides: 5, width: 390, height: 380, cornerRadius: 62 });
const ring = together([ellipse({ width: 340, height: 440 }), { contours: [{ closed: true,
  knots: ellipse({ width: 198, height: 306 }).contours[0].knots.toReversed().map(([x, y, a, b, c, d]) => [x, y, c, d, a, b]),
}] }]);
const small = { width: 116, height: 106 }, big = { width: 222, height: 219 };
const accent = "#b18cff";
type Art = ReturnType<typeof artwork>;
interface Memory { readonly prepared?: Prepared; readonly a?: Art; readonly b?: Art; readonly first?: number; readonly last?: number | null }

function sample(path: Path, name: "from" | "to", grip: Prepared["grip"]) {
  const at = around(boxOf(path), small, 16), ink = name === "from" ? "#319780" : "#8861c8";
  return plot({ ...small, sheet: blank, lines: p => outline(p, path, at, small, ink) }, p => {
    if (!typeOf(name)) p.rect(0, 0, small.width, small.height, { fill: "#fffbed66" });
    if (!grip) return;
    const track = ruler(grip[name]), start = name === "from" ? grip.start : grip.end;
    const key = name === "from" ? "first" : "last", line = { ...track, ring: true } as Rail;
    handle(p, at.at(line.at(start * line.length).position), {
      dot: ink, r: 7, id: key, onDrag: { first: grip.start, last: grip.end, [key]: rider(line, start, at.scale) },
      onRightPress: { first: 0, last: null },
    });
  }).ports({ input: name });
}

export default node({
  name: "Morph", accent,
  description: "Turn one outline into another. Drag the first points to pair them, or right-click to match them again",
  tags: ["morph", "path", "shape tween", "blend shapes", "interpolate", "transition", "letters", "vector", "hole", "first vertex"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M2 3h9v9H2z"/><circle cx="11.5" cy="11.5" r="5" fill="#b18cff" fill-opacity=".45"/>
  </svg>`,
  settings: { first: setting(number(), 0), last: setting(number(), null) },
  inputs: {
    from: input(shape, null, "The starting path, drawing or letters."),
    to: input(shape, null, "The final path, drawing or letters."),
    progress: input(number({ span: [0, 1], unit: "%" }), 0.5, "How far the shape has changed, from 0 to 1."),
  },
  outputs() {
    const ink = painted();
    const kind = ink ? drawing() : path();
    return { shape: output<Path | Drawing>(kind, "The changing outline, including paint when either input is a drawing or letters.", { label: ink ? "Drawing" : "Path" }) };
  },
  execute({ from, to, progress, first, last }, known: Memory): { shape: Path | Drawing; a: Art; b: Art; prepared: Prepared } | null {
    if (!from || !to || progress === null) return null;
    const a = artwork(from), b = artwork(to);
    const same = known.a === a && known.b === b && known.first === first && known.last === last;
    const prepared = same && known.prepared || prepare(a, b, first, last, known.prepared);
    const result = morph(a, b, prepared, progress);
    return { shape: result, a, b, prepared };
  },
  display({ from, to, first, last, progress }, made) {
    const a = artwork(from ?? stone), b = artwork(to ?? ring);
    const preview = !typeOf("from") || !typeOf("to");
    const prepared: Prepared | undefined = preview && a.path.contours.every(c => c.closed) && b.path.contours.every(c => c.closed)
      ? prepare(a, b, first, last) : made.prepared;
    const shown = preview && prepared && progress !== null ? morph(a, b, prepared, progress) : made.shape;
    const { path: result = null, drawing: art } = shown ? artwork(shown) : {};
    const at = around(boxOf(together([a.path, b.path])), big, 22);
    const tone = toneFor(art);
    const face = plot({
      ...big, sheet: (p, size) => blank(p, size, tone), picture: art && picture([art], big, at),
      lines: art ? undefined : p => outline(p, result, at, big, accent),
    }, p => {
      if (!result) return void p.show(null, 0, 0, big.width, big.height);
      for (const { knots } of result.contours) {
        if (knots.length > 96) continue;
        knots.forEach(([x, y], i) => p.circle(...at.at([x, y]), i ? 1.8 : 3, i ? "#594784" : "fault"));
      }
      if (preview) p.rect(0, 0, big.width, big.height, { fill: "#fffbed55" });
    }).ports({ output: "shape" });
    return plate(row(column(sample(a.path, "from", prepared?.grip), sample(b.path, "to", prepared?.grip)), face), field("progress"));
  },
});
