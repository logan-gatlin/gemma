import { type Gappy, choice, gp, input, instruments, node, number, output, ui, type Size, type Tools, type Vector2, type Vector4, type View, setting } from "@gemma/core";
import { dense, filled, keysOf, memo } from "@gemma/core/internal.ts";
import { around, blank, board, hairline, picture } from "./board.ts";
import { boxOf, drawing } from "./drawing.ts";
import { assemble, pieces, silhouette, specimen, type Piece } from "./pieces.ts";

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
  const places = boxes(elements), at = frame(places);
  return { places, at, outline: silhouette(elements), picture: picture([assemble(elements)], sheet, at) };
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

export default node({
  name: "Pick Text",
  description: "Part some letters, words or lines from the rest of a text",
  tags: ["letters", "text", "characters", "lines", "title", "select", "words", "range", "part", "type", "highlight", "split", "typography", "kinetic", "typewriter"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 12.4H11.6V3.4H2Z" fill="#ffd84a" stroke="none"/><path d="M4.2 10.4 6.8 5.2 9.4 10.4" stroke="#20282b"/><path d="M15 2V14M13 2H17M13 14H17" stroke="#ffd84a"/>
  </svg>`,
  settings: { by: setting(choice(...keysOf(kinds)), "Words") },
  inputs: {
    textPieces: input(pieces(), null, "The letters, words or lines to pick from."),
    first: input(number({ step: 1 }), 0, "Which piece is the first to pick, counted from 0."),
    count: input(number({ min: 0, step: 1 }), 1, "How many pieces to pick."),
  },
  outputs: {
    pickedPieces: output(pieces(), "The picked pieces, one by one."),
    restPieces: output(pieces(), "The other pieces, one by one."),
    restDrawing: output(drawing(), "The other pieces as one drawing."),
  },
  execute({ textPieces, by, ...range }) {
    if (!textPieces || !filled(range)) return null;
    const { picked, rest } = split(there(textPieces), range, by);
    return { pickedPieces: picked, restPieces: rest, restDrawing: assemble(rest) };
  },
  actions: {
    pick({ start, connected, from, dx, dy }) {
      const elements = connected.includes("textPieces") ? there(start.textPieces ?? []) : specimen();
      if (!elements.length) return {};
      const { places, at } = still(elements), driven = connected.includes("first");
      const spanAt = (x: number, y: number) => elements[nearest(places, at.from([x, y]))][kinds[start.by]];
      const a = spanAt(from.x, from.y), b = spanAt(from.x + dx, from.y + dy), first = driven ? floor(start.first ?? 0) : min(a[0], b[0]);
      return { first, count: max(0, max(a[1], b[1]) - first + 1) };
    },
  },
  display(context) {
    const { config: { by }, ports } = context, preview = !ports.textPieces.connected;
    const elements = preview ? specimen() : there(ports.textPieces.value ?? []), range = instruments.samples(context, ["first", "count"]);
    const { places, at, outline, picture } = still(elements), known = filled(range) ? split(elements, range, by).picked : null;
    const picked = new Set(known), fixed = ports.first.connected && ports.count.connected;
    const base = (p: Tools, size: Size) => {
      blank(p, size);
      const marked = marker(places.filter((_, i) => picked.has(elements[i])), at);
      if (marked) p.draw.path(marked, { fill: fixed ? instruments.mint + "90" : "#ffd84ac0" });
    };
    const face = board({ ...sheet, note: !elements.length && "—", sheet: base, picture }, p => {
      hairline(p, outline, at, sheet);
      if (preview) p.veil({ ground: instruments.paper });
    }, elements.length ? [gp.div().absolute().inset(0).cursor("text").onDrag(!!known && !fixed && ui.action("pick"), { follows: true })] : []);
    return [ui.column([
      instruments.mount(face, { textPieces: sheet.height / 2 }, { pickedPieces: sheet.height / 2 - instruments.jack - 12, restPieces: sheet.height / 2, restDrawing: sheet.height / 2 + instruments.jack + 12 }),
      ui.number("first", { min: 0 }),
      ui.number("count"),
      ui.select("by", { label: "Pick" }),
    ])];
  },
});
