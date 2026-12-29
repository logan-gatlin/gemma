import { canvas, type Pen } from "@gemma/ui";
import { breaks } from "./formats.ts";

export const width = 304;
const pitch = 18, step = 7.03, gutter = 34, columns = Math.floor((width - gutter - 8) / step);

interface Place { readonly line: number; readonly character: number }
interface Line { readonly number: number | null; readonly wrong: boolean; readonly words: string; readonly colors: readonly string[] }
interface Look { readonly rows: number; readonly place?: Place | false; readonly inks?: (words: string, line: number) => readonly string[]; readonly wraps?: boolean; readonly preview?: boolean }

const heightOf = (rows: number) => 12 + rows * pitch;

function linesOf(text: string, { rows, place, inks, wraps = true }: Look) {
  const lines = breaks();
  let line = 1, at = 0;
  const first = place ? Math.max(1, place.line - (place.character ? 1 : 2)) : 1;
  while (line < first) {
    if (!lines.exec(text)) break;
    at = lines.lastIndex;
    line++;
  }
  const shown: Line[] = [];
  while (shown.length < rows && at <= text.length) {
    const next = lines.exec(text), end = next?.index ?? text.length;
    const wrong = !!place && place.line === line, skip = wrong && place.character > columns ? place.character - columns / 2 | 0 : 0;
    const most = !wraps || end - at < 4 * columns && place ? 1 : rows;
    const words = text.slice(at + skip, Math.min(end, at + skip + columns * most + 1)).replaceAll("\t", " ");
    const colors = inks?.(words, line) ?? [];
    for (let i = 0; i < Math.max(1, words.length) && i < columns * most && shown.length < rows; i += columns) {
      const cut = i + columns >= columns * most && words.length > i + columns;
      shown.push({ number: i ? null : line, wrong: wrong && !(i && skip), words: cut ? words.slice(i, i + columns - 1) + "…" : words.slice(i, i + columns), colors: colors.slice(i, i + columns) });
    }
    if (!next) break;
    at = lines.lastIndex;
    line++;
  }
  return shown;
}

export function page(text: string, look: Look, foot: (p: Pen, y: number) => void) {
  const glass = heightOf(look.rows), height = glass + 34, opacity = look.preview ? 0.45 : 1;
  return canvas(width, height, p => {
    p.rect(0, 0, width, glass, "glass");
    p.rect(0, glass + 3, width, 31, "glass");
    foot(p, glass + 3);
    if (!text) return void p.show(null, 0, 0, width, glass);
    p.path([[gutter - 7, 6], [gutter - 7, glass - 6]], { stroke: "faint", opacity: 0.55 });
    linesOf(text, look).forEach(({ number, words, colors, wrong }, i) => {
      const y = 6 + pitch * i;
      if (wrong) p.path([[5, y], [width - 5, y], [width - 5, y + pitch], [5, y + pitch]], { fill: "fault", opacity: 0.18 });
      if (number) p.show(String(number), 2, y, gutter - 14, pitch, { size: Math.min(10, 36 / String(number).length), color: wrong ? "fault" : "faint", align: "end" });
      for (let from = 0; from < words.length;) {
        let to = from + 1;
        while (to < words.length && colors[to] === colors[from]) to++;
        const x = gutter + step * from, part = words.slice(from, to).toWellFormed();
        if (part.trim()) p.show(part, x, y, width - x - 4, pitch, { size: 12, font: "code", color: wrong && colors[from] === "faint" ? "quiet" : colors[from] ?? "cable", align: "start", opacity });
        from = to;
      }
    });
  });
}
