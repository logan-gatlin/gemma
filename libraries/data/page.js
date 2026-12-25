import { gp, instruments } from "@gemma/core";

export const width = 264, pitch = 17;
const step = 7.03, gutter = 34, columns = Math.floor((width - gutter - 8) / step);

export const heightOf = rows => 12 + rows * pitch;

export function linesOf(text, { rows, place, inks, wraps = true }) {
  let line = 1, at = 0;
  const first = place ? Math.max(1, place.line - (place.character ? 1 : 2)) : 1;
  while (line < first) {
    at = text.indexOf("\n", at) + 1;
    line++;
  }
  const shown = [];
  while (shown.length < rows && at <= text.length) {
    const next = text.indexOf("\n", at), end = next < 0 ? text.length : next;
    const wrong = place?.line === line, skip = wrong && place.character > columns ? place.character - columns / 2 | 0 : 0;
    const most = !wraps || end - at < 4 * columns && place ? 1 : rows;
    const words = text.slice(at + skip, Math.min(end, at + skip + columns * most + 1)).replaceAll("\t", " ").replace(/\r$/, "");
    const colors = inks(words, line);
    for (let i = 0; i < Math.max(1, words.length) && i < columns * most && shown.length < rows; i += columns) {
      const cut = i + columns >= columns * most && words.length > i + columns;
      shown.push({ number: i ? null : line, wrong: wrong && !(i && skip), words: words.slice(i, i + columns - cut) + (cut ? "…" : ""), colors: colors.slice(i, i + columns) });
    }
    if (next < 0) break;
    at = next + 1;
    line++;
  }
  return shown;
}

export function sheet(p, rows, bare) {
  const height = heightOf(rows);
  p.well(0, 0, width, height);
  p.line(gutter - 7, 5, gutter - 7, height - 5, instruments.grid);
  p.note(bare && "—", { y: height / 2 });
}

export const print = (lines, height, veiled) => instruments.face(width, height, ({ draw, veil }) => {
  const { low, dim, red } = instruments;
  lines.forEach(({ number, words, colors, wrong }, i) => {
    const y = 6 + pitch * i;
    if (wrong) draw.rect(5, y, width - 10, pitch, { fill: gp.fade(red, 0.18) });
    if (number) draw.text(number, gutter - 12, y + pitch - 5, { size: Math.min(10, 50 / String(number).length), color: wrong ? red : dim, align: "end" });
    for (let from = 0; from < words.length;) {
      let to = from + 1;
      while (to < words.length && colors[to] === colors[from]) to++;
      if (words.slice(from, to).trim()) draw.text(words.slice(from, to), gutter + step * from, y + pitch - 5, { size: 12, color: wrong && colors[from] === dim ? low : colors[from], align: "start" });
      from = to;
    }
  });
  if (veiled) veil({ height: veiled });
}).fontFamily("monospace").absolute().inset(0);
