import { all, type Span, type Unit } from "@gemma/core";
import { plugged } from "@gemma/core/internal.ts";
import { column, field, plate, row } from "@gemma/ui";
import { around, blank, handle, outline, picture, plot, toneFor } from "./board.ts";
import { boxOf, type Drawing } from "./drawing.ts";
import { ruler, type Path } from "./knots.ts";
import { artwork, prepare, morph, type Prepared } from "./morph-paint.ts";
import { ellipse, polygon, together } from "./outlines.ts";
import type { Piece } from "./pieces.ts";
import { rider, type Rail } from "./rail.ts";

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
    if (!plugged(name)) p.rect(0, 0, small.width, small.height, { fill: "#fffbed66" });
    if (!grip) return;
    const track = ruler(grip[name]), start = name === "from" ? grip.start : grip.end;
    const key = name === "from" ? "first" : "last", line = { ...track, ring: true } as Rail;
    const move = rider(line, start, at.scale);
    handle(p, at.at(line.at(start * line.length).position), {
      dot: ink, r: 7, id: key,
      onDrag: pull => ({ first: grip.start, last: grip.end, [key]: move(pull) }),
      onRightPress: { first: 0, last: undefined },
    });
  }).ports({ input: name });
}

type Shape = Path | Drawing | readonly (Piece | null)[];
type Row<A, B> = {
  /** The starting path, drawing or letters. */
  from: A | null;
  /** The final path, drawing or letters. */
  to: B | null;
  /** How far the shape has changed, from 0 to 1. */
  progress: Span<0, 1> & Unit<"%"> | null;
};

type Result<A, B> = {
  /** The changing outline, including paint when either input is a drawing or letters. */
  shape: (A extends Path ? B extends Path ? Path : Drawing : Drawing) | null;
};

export default class Morph<A extends Shape, B extends Shape> {
  static meta = {
    name: "Morph",
    accent,
    description: "Turn one outline into another. Drag the first points to pair them, or right-click to match them again",
    tags: ["morph", "path", "shape tween", "blend shapes", "interpolate", "transition", "letters", "vector", "hole", "first vertex"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M2 3h9v9H2z"/><circle cx="11.5" cy="11.5" r="5" fill="#b18cff" fill-opacity=".45"/>
    </svg>`,
  };
  progress: Span<0, 1> & Unit<"%"> = 0.5;
  first = 0;
  last: number | null = null;
  private history: Memory[] = [];

  execute(given: readonly Row<A, B>[]): Result<A, B>[] {
    const { first, last } = this;
    this.history.length = given.length;
    return given.map(({ from, to, progress }, i) => {
      if (!from || !to || progress === null) {
        this.history[i] = {};
        return { shape: null };
      }
      const known = this.history[i] ?? {};
      const a = artwork(from), b = artwork(to);
      const same = known.a === a && known.b === b && known.first === first && known.last === last;
      const prepared = same && known.prepared || prepare(a, b, first, last, known.prepared);
      if (!same) this.history[i] = { a, b, prepared, first, last };
      return { shape: morph(a, b, prepared, progress) };
    }) as Result<A, B>[];
  }

  display({ from, to, progress }: Row<A, B>) {
    const { first, last } = this;
    const { outputs, index } = all<Morph<A, B>>(), made = outputs[index];
    const a = artwork(from ?? stone), b = artwork(to ?? ring);
    const preview = !plugged("from") || !plugged("to");
    const prepared: Prepared | undefined = preview && a.path.contours.every(c => c.closed) && b.path.contours.every(c => c.closed)
      ? prepare(a, b, first, last) : this.history[index]?.prepared;
    const shown = preview && prepared && progress !== null ? morph(a, b, prepared, progress) : made?.shape;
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
  }
}
