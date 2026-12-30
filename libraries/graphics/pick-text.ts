import { dense, type Gappy, type Pull, type Vector2, type Vector4, type View, type Step, type Range } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { filled, memo, plugged } from "@gemma/core/internal.ts";
import { around, blank, hairline, picture, plot, sheen, toneFor } from "./board.ts";
import { boxOf, type Drawing } from "./drawing.ts";
import { assemble, silhouette, specimen, type Piece } from "./pieces.ts";

const { floor, max, min } = Math;
const sheet = { width: 340, height: 272 }, accent = "#ffd84a";
const kinds = { Letters: "characters", Words: "words", Lines: "lines" } as const;
type Boxed = ReturnType<typeof boxes>;

function split(elements: readonly Piece[], { first, count }: { readonly first: number; readonly count: number }, by: keyof typeof kinds) {
  const from = floor(first), to = from + floor(count) - 1, key = kinds[by];
  const sets = Map.groupBy(elements, ({ [key]: [a, b] }) => to >= from && a <= to && b >= from);
  return { picked: sets.get(true) ?? [], rest: sets.get(false) ?? [] };
}

const there = memo((given: readonly (Gappy<Piece> | null)[]) => dense(given.filter(piece => piece !== null)));

function boxes(elements: readonly Piece[]) {
  const rows = new Map<number, { bottom: number; top: number }>(), all = elements.map(({ position: [x, y], drawing, lines: [line] }) => {
    const [left, bottom, right, top] = boxOf(drawing), row = rows.get(line) ?? { bottom: Infinity, top: -Infinity };
    rows.set(line, row);
    row.bottom = min(row.bottom, y + bottom);
    row.top = max(row.top, y + top);
    return { row, left: x + left, right: x + right };
  });
  return all.map(({ row, ...box }) => ({ ...box, ...row, row }));
}
const frame = (places: Boxed) => around(places.length ? places.reduce<Vector4>(([l, b, r, t], { left, bottom, right, top }) =>
  [min(l, left), min(b, bottom), max(r, right), max(t, top)], [Infinity, Infinity, -Infinity, -Infinity]) : null, sheet, 26);
const still = memo((elements: readonly Piece[]) => {
  const places = boxes(elements), at = frame(places), drawing = assemble(elements);
  return { places, at, drawing, outline: silhouette(elements), picture: picture([drawing], sheet, at) };
});

function nearest(all: Boxed, [x, y]: Vector2) {
  const outside = (n: number, low: number, high: number) => max(low - n, n - high, 0);
  const far = all.map(box => [outside(y, box.bottom, box.top), outside(x, box.left, box.right)]);
  return far.reduce((best, [dy, dx], i) => dy < far[best][0] || dy === far[best][0] && dx < far[best][1] ? i : best, 0);
}

function marker(places: Boxed, at: View) {
  return [...Map.groupBy(places, place => place.row).values()].map(line => {
    const [x0, y0] = at.at([min(...line.map(place => place.left)), line[0].top]), [x1, y1] = at.at([max(...line.map(place => place.right)), line[0].bottom]);
    return `M${(x0 - 3).toFixed(2)} ${(y0 - 3).toFixed(2)}H${(x1 + 3).toFixed(2)}V${(y1 + 3).toFixed(2)}H${(x0 - 3).toFixed(2)}Z`;
  }).join("");
}

type Row = {
  /** The letters, words or lines to pick from. */
  textPieces: readonly (Piece | null)[] | null;
  /** Which piece is the first to pick, counted from 0. */
  first: Step<1> | null;
  /** How many pieces to pick. */
  count: Range<0> & Step<1> | null;
};

type Result = {
  /** The picked pieces, one by one. */
  pickedPieces: readonly (Piece | null)[] | null;
  /** The other pieces, one by one. */
  restPieces: readonly (Piece | null)[] | null;
  /** The other pieces as one drawing. */
  restDrawing: Drawing | null;
};

export default class PickText {
  static meta = {
    name: "Pick Text",
    description: "Part some letters, words or lines from the rest of a text",
    tags: ["letters", "text", "characters", "lines", "title", "select", "words", "range", "part", "type", "highlight", "split", "typography", "kinetic", "typewriter"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 12.4H11.6V3.4H2Z" fill="#ffd84a" stroke="none"/><path d="M4.2 10.4 6.8 5.2 9.4 10.4" stroke="#20282b"/><path d="M15 2V14M13 2H17M13 14H17" stroke="#ffd84a"/>
    </svg>`,
  };
  first: Step<1> = 0;
  count: Range<0> & Step<1> = 1;
  by: "Letters" | "Words" | "Lines" = "Words";

  execute(given: readonly Row[]): Result[] {
    const { by } = this;
    return given.map(({ textPieces, ...range }) => {
      if (!textPieces || !filled(range)) return { pickedPieces: null, restPieces: null, restDrawing: null };
      const { picked, rest } = split(there(textPieces), range, by);
      return { pickedPieces: picked, restPieces: rest, restDrawing: assemble(rest) };
    });
  }

  display({ textPieces, first, count }: Row) {
    const { by } = this;
    const preview = !plugged("textPieces"), driven = plugged("first"), fixed = driven && plugged("count");
    const elements = preview ? specimen() : there(textPieces ?? []), range = { first, count };
    const { places, at, drawing, outline, picture } = still(elements), tone = toneFor(drawing), known = filled(range) && !!elements.length;
    const picked = new Set(filled(range) ? split(elements, range, by).picked : []);
    const marked = marker(places.filter((_, i) => picked.has(elements[i])), at);
    const face = plot({
      ...sheet, picture, lines: p => hairline(p, outline, at, sheet),
      sheet(p, size) {
        blank(p, size, tone);
        if (marked) p.draw.path(marked, { fill: fixed ? "#78eacd90" : "#ffd84ac0" });
      },
    }, p => {
      if (!elements.length) p.show(null, 0, 0, sheet.width, sheet.height);
      if (preview) p.rect(0, 0, sheet.width, sheet.height, { fill: sheen(tone), opacity: 0.56 });
    });
    if (known && !fixed) {
      const spanAt = (x: number, y: number) => elements[nearest(places, at.from([x, y]))][kinds[by]];
      const pick = ({ from, dx, dy }: Pull) => {
        const a = spanAt(from.x, from.y), b = spanAt(from.x + dx, from.y + dy);
        const start = driven ? floor(range.first) : min(a[0], b[0]);
        return { first: start, count: max(0, max(a[1], b[1]) - start + 1) };
      };
      face.cursor("text").onDrag(pick, { follows: true });
    }
    const gap = 59 / sheet.height;
    return plate(
      face.ports({ input: "textPieces", output: "restPieces" }).ports({ output: "pickedPieces", at: 0.5 - gap }).ports({ output: "restDrawing", at: 0.5 + gap }),
      field("first", { min: 0 }), field("count"), field("by", { label: "Pick" }),
    );
  }
}
