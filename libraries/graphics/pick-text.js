import { gp, input, choice, instruments, number, output, ui } from "@gemma/core";
import { around, blank, board, hairline, picture } from "./board.js";
import { boxOf, drawing, memo } from "./drawing.js";
import { assemble, pieces, silhouette, specimen } from "./pieces.js";

const { floor, max, min } = Math;
const sheet = { width: 340, height: 272 }, accent = "#ffd84a";
const kinds = { Letters: "characters", Words: "words", Lines: "lines" };

function split(elements, { first, count }, by) {
  const from = floor(first), to = from + floor(count) - 1, key = kinds[by];
  const { true: picked = [], false: rest = [] } = Object.groupBy(elements, ({ [key]: [a, b] }) => to >= from && a <= to && b >= from);
  return { picked, rest };
}

function boxes(elements) {
  const rows = new Map(), all = elements.map(({ position: [x, y], drawing, lines: [line] }) => {
    const [left, bottom, right, top] = boxOf(drawing);
    if (!rows.has(line)) rows.set(line, { bottom: Infinity, top: -Infinity });
    const row = rows.get(line);
    row.bottom = min(row.bottom, y + bottom);
    row.top = max(row.top, y + top);
    return { row, left: x + left, right: x + right };
  });
  return all.map(({ row, ...box }) => ({ ...box, ...row, row }));
}
const frame = places => around(places.length ? places.reduce(([l, b, r, t], { left, bottom, right, top }) =>
  [min(l, left), min(b, bottom), max(r, right), max(t, top)], [Infinity, Infinity, -Infinity, -Infinity]) : null, sheet, 26);
const still = memo(elements => {
  const places = boxes(elements), at = frame(places);
  return { places, at, outline: silhouette(elements), picture: picture([assemble(elements)], sheet, at) };
});

function nearest(all, [x, y]) {
  const outside = (n, low, high) => max(low - n, n - high, 0);
  const far = all.map(box => [outside(y, box.bottom, box.top), outside(x, box.left, box.right)]);
  return far.reduce((best, [dy, dx], i) => dy < far[best][0] || dy === far[best][0] && dx < far[best][1] ? i : best, 0);
}

function marker(places, at) {
  return [...Map.groupBy(places, place => place.row).values()].map(line => {
    const [x0, y0] = at.at([min(...line.map(place => place.left)), line[0].top]), [x1, y1] = at.at([max(...line.map(place => place.right)), line[0].bottom]);
    return `M${(x0 - 3).toFixed(2)} ${(y0 - 3).toFixed(2)}H${(x1 + 3).toFixed(2)}V${(y1 + 3).toFixed(2)}H${(x0 - 3).toFixed(2)}Z`;
  }).join("");
}

export default {
  name: "Pick Text",
  description: "Part some letters, words or lines from the rest of a text",
  tags: ["text", "letters", "characters", "words", "lines", "select", "range", "part", "highlight", "split", "title", "type", "typography", "kinetic"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 12.4H11.6V3.4H2Z" fill="#ffd84a" stroke="none"/><path d="M4.2 10.4 6.8 5.2 9.4 10.4" stroke="#20282b"/><path d="M15 2V14M13 2H17M13 14H17" stroke="#ffd84a"/>
  </svg>`,
  inputs: {
    textPieces: input(pieces(), null, "The letters, words or lines to pick from."),
    first: input(number(), 0, "Which piece is the first to pick, counted from 0."),
    count: input(number(), 1, "How many pieces to pick."),
  },
  outputs: {
    pickedPieces: output(pieces(), "The picked pieces, one by one."),
    restPieces: output(pieces(), "The other pieces, one by one."),
    restDrawing: output(drawing(), "The other pieces as one drawing."),
  },
  config: { by: "Words" },
  validate: { by: choice(...Object.keys(kinds)) },
  pixels: false,
  execute({ inputs: { textPieces: elements, ...range }, config: { by } }) {
    if (elements === null || range.first === null || range.count === null) return null;
    const { picked, rest } = split(elements, range, by);
    return { pickedPieces: picked, restPieces: rest, restDrawing: assemble(rest) };
  },
  actions: {
    pick({ start: { by }, inputs, connected, from, dx, dy }) {
      const elements = connected.includes("textPieces") ? inputs.textPieces : specimen();
      if (!elements?.length) return {};
      const { places, at } = still(elements), driven = connected.includes("first");
      const [a, b] = [[from.x, from.y], [from.x + dx, from.y + dy]]
        .map(spot => elements[nearest(places, at.from(spot))][kinds[by]]);
      const first = driven ? floor(inputs.first) : min(a[0], b[0]);
      return { first, count: max(0, max(a[1], b[1]) - first + 1) };
    },
  },
  display(context) {
    const { config: { by }, ports } = context, preview = !ports.textPieces.connected;
    const elements = preview ? specimen() : ports.textPieces.value ?? [], range = { first: instruments.sample(context, "first"), count: instruments.sample(context, "count") };
    const { places, at, outline, picture } = still(elements), known = range.first !== null && range.count !== null;
    const picked = new Set(known ? split(elements, range, by).picked : []), fixed = ports.first.connected && ports.count.connected;
    const base = (p, size) => {
      blank(p, size);
      const marked = marker(places.filter((_, i) => picked.has(elements[i])), at);
      if (marked) p.draw.path(marked, { fill: fixed ? instruments.mint + "90" : "#ffd84ac0" });
    };
    const face = board({ ...sheet, note: !elements.length && "—", sheet: base, picture }, p => {
      hairline(p, outline, at, sheet);
      if (preview) p.veil({ ground: instruments.paper });
    }, elements.length ? [gp.div().absolute().inset(0).cursor("text").onDrag(known && !fixed && ui.action("pick"), { follows: true })] : []);
    return [ui.column([
      instruments.mount(face, { textPieces: sheet.height / 2 }, { pickedPieces: sheet.height / 2 - instruments.jack - 12, restPieces: sheet.height / 2, restDrawing: sheet.height / 2 + instruments.jack + 12 }),
      ui.number("first", { format: "integer", min: 0 }),
      ui.number("count", { format: "integer", min: 0 }),
      ui.select("by", { options: Object.keys(kinds), label: "Pick" }),
    ])];
  },
};
