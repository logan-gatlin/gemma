import { dense, any, array, gp, node, output, struct, type Limits, type Pull, type Color, setting, string, number } from "@gemma/core";
import { cellEdit, clamp, memo, palette, readHex } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { cell } from "./sheet.ts";
import { blockOf, clear, columnsOf, kindOf, recordsOf, typeOf, type Cell } from "./formats.ts";

const width = 484, gutter = 54, side = 30, head = 32, pitch = 28, rows = 8, most = 4, bar = 24, room = 10_000;
const page = rows * pitch, inner = width - gutter - side;

interface Sheet { readonly names: readonly string[]; readonly rows: readonly (readonly string[])[] }
interface View { readonly table: Sheet; readonly top: number; readonly left: number }
interface Column { readonly kind: Cell; readonly side?: "Right" | "Center"; readonly gaps: boolean; readonly wanted?: Cell; readonly empty?: boolean; readonly loose?: boolean }

const sides: { readonly [K in Cell]?: Column["side"] } = { number: "Right", comma: "Right", truth: "Center" };

const reads = (words: string) => {
  const kind = kindOf(1, () => words, clear);
  return kind === "comma" ? "number" : kind === "glass" ? "color" : kind;
};

function columnAt(rows: Sheet["rows"], k: number): Column {
  const kind = kindOf(rows.length, i => rows[i][k], clear), side = sides[kind], gaps = rows.some(row => !row[k]);
  if (kind === "color" || kind === "glass") return { kind, wanted: "color", gaps };
  if (kind !== "text") return { kind, side, gaps };
  const found = Map.groupBy(rows.map(row => row[k]).filter(Boolean).map(reads), kind => kind), count = found.values().reduce((sum, { length }) => sum + length, 0);
  const [wanted] = [...found].find(([, { length }]) => length > count / 2) ?? [];
  return { kind, gaps, empty: !count, loose: found.size > 1 || !count, wanted: wanted === kind ? undefined : wanted };
}

const columnsIn = memo((table: Sheet) => table.names.map((_, k) => columnAt(table.rows, k)));

const shadeAt = ({ rows }: Sheet, i: number, k: number) => {
  const words = rows[i]?.[k];
  return words && reads(words) === "color" ? readHex(words) : null;
};

function place({ table: { names, rows: lines }, top, left }: View) {
  const down = Math.max(0, lines.length + 1 - rows), across = Math.max(0, names.length - most);
  return { down, across, top: Math.min(Math.floor(top), down), left: Math.min(Math.floor(left), across), shown: Math.min(names.length, most) };
}

export default node({
  name: "Table",
  settings: {
    table: setting(struct({ names: array(string()), rows: array(array(string())) }), { names: ["Name", "Value"], rows: [] } as Sheet, "", { check(table: Sheet) { if (!table.names.length) throw "A table needs a name for a column"; } }),
    top: setting(number({ min: 0, step: 1 }), 0),
    left: setting(number({ min: 0, step: 1 }), 0),
  },
  outputs({ table }) {
    const titles = columnsOf(table.names);
    const record = struct(Object.fromEntries(columnsIn(table).map(({ kind, gaps, loose }, k) => [titles[k], loose ? any() : typeOf(kind, gaps)])));
    return { data: output(array(record), "One record for each row, with the columns as names.") };
  },
  execute({ table }) {
    const sheet = dense(table);
    return { data: recordsOf(sheet.names, sheet.rows, columnsIn(sheet).map(({ kind }) => kind)) };
  },
  display({ table: data, top, left: start }) {
    const table = dense(data), { names, rows: lines } = table, count = names.length;
    const { down, across, top: first, left, shown } = place({ table, top, left: start });
    const fill = memo((pull: Pull): Partial<View> => {
      const { path: [part, ...at], text, gesture } = cellEdit(pull), from = part === "names" ? -1 : Number(at[0]), col = Number(at.at(-1));
      const show = (last: number) => ({ top: from < 0 ? first : Math.min(from, Math.max(first, last + 1 - rows)), left: clamp(left, col + 1 - most, col) });
      if (gesture === "go") return from > lines.length ? {} : show(from);
      const block = blockOf(text), titles = [...names], result = [...lines];
      if (from === lines.length && block.every(cells => cells.every(cell => !cell))) return {};
      block.forEach((cells, i) => {
        while (titles.length < col + cells.length) titles.push("");
        const line = from + i < 0 ? titles : [...result[from + i] ?? []];
        while (line.length < col) line.push("");
        line.splice(col, cells.length, ...cells);
        if (line !== titles) result[from + i] = line;
      });
      if (titles.length * result.length > room && titles.length * result.length > count * lines.length)
        throw `A table has room for ${room.toLocaleString("en")} cells. Save this as a CSV file and read it with Load.`;
      return { table: { ...table, names: titles, rows: result }, ...gesture !== "drag" && show(from + block.length) };
    });
    const edits = { table: (p: Pull) => fill(p).table, top: (p: Pull) => fill(p).top, left: (p: Pull) => fill(p).left };
    const at = (n: number) => n < 0 ? ["names", n + count] : ["rows", Math.floor(n / count), n % count];
    const near = (n: number) => ({ path: at(n), below: at(n + count), next: at(n + 1), previous: n > -count ? at(n - 1) : undefined });
    const wide = inner / shown, height = head + page + (across ? bar : 0), titles = columnsOf(names), looks = columnsIn(table);
    const x = (k: number) => gutter + (k - left) * wide, y = (i: number) => head + (i - first) * pitch;
    const columns = Array.from({ length: shown }, (_, i) => left + i), seen = Array.from({ length: rows }, (_, i) => first + i).filter(i => i <= lines.length);
    const end = head + seen.length * pitch, cross = count > 1 ? 23 : 0;
    const paper = canvas(width, height, p => {
      p.rect(0, 0, width, height, "paper");
      p.rect(2, 2, width - 4, head - 2, "#f1ecdb");
      p.rect(2, head, width - 4, 1, "#d3cdb8");
      for (const pos of [...columns.map(x), width - side]) p.rect(pos, 2, 1, end - 2, "#d3cdb8");
      for (const i of seen) {
        const pos = y(i), add = i === lines.length;
        p.rect(2, pos + pitch, width - side - 2, 1, "#d3cdb8");
        if (add) p.show("+", 2, pos, gutter - 4, pitch, { size: 21, onPress: { table: () => ({ ...table, rows: [...lines, []] }), top: Math.max(first, i + 2 - rows) } });
        else {
          p.show("×", 2, pos, 22, pitch, { size: 17, color: "quiet", onPress: { table: () => ({ ...table, rows: lines.toSpliced(i, 1) }) } });
          const to = (dy: number) => clamp(i + Math.round(dy / pitch), 0, lines.length - 1);
          p.show(String(i), 24, pos, gutter - 26, pitch, { size: 12, color: "quiet", cursor: "ns-resize", onDrag: {
            table: ({ dy }) => ({ ...table, rows: lines.toSpliced(i, 1).toSpliced(to(dy), 0, lines[i]) }),
            top: ({ dy }) => clamp(first, to(dy) + 1 - rows, to(dy)),
          } });
        }
      }
      if (cross) for (const k of columns) p.show("×", x(k) + wide - cross, 1, cross, head - 1, { color: "quiet", size: 17, onPress: {
        table: () => ({ ...table, names: names.toSpliced(k, 1), rows: lines.map(line => line.toSpliced(k, 1)) }),
      } });
      p.show("+", width - side, 1, side - 2, head - 1, { size: 21, onPress: {
        table: () => ({ ...table, names: [...names, ""] }), left: Math.max(0, count + 1 - most),
      } });
      if (down) {
        const track = page - 52, length = Math.max(20, track * rows / (lines.length + 1)), run = track - length, pos = width - side;
        p.rect(pos + 10, head + 26, 10, track, { fill: "#ddd7c4", radius: 5 });
        p.rect(pos + 11, head + 26 + run * first / down, 8, length, "steel");
        p.rect(pos, head + 26, side, track, { cursor: "ns-resize", onDrag: { top: ({ dy }) => clamp(Math.round(first + dy * down / run), 0, down) } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "▴" : "▾", pos, dir < 0 ? head : head + page - 26, side, 26, { color: "quiet", size: 17, onPress: { top: clamp(first + dir, 0, down) } });
      }
      if (across) {
        const track = inner - 52, length = Math.max(20, track * most / count), run = track - length;
        p.rect(gutter + 26, height - 17, track, 10, { fill: "#ddd7c4", radius: 5 });
        p.rect(gutter + 26 + run * left / across, height - 16, length, 8, "steel");
        p.rect(gutter + 26, height - bar, track, bar, { cursor: "ew-resize", onDrag: { left: ({ dx }) => clamp(Math.round(left + dx * across / run), 0, across) } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "◂" : "▸", dir < 0 ? gutter : width - side - 26, height - bar, 26, bar, { color: "quiet", size: 17, onPress: { left: clamp(left + dir, 0, across) } });
      }
    });
    const sheet = gp.div().relative().size(width, height).child(paper).ports({ output: "data", at: (head + page / 2) / height });
    for (const k of columns) {
      const { kind, wanted, empty, side } = looks[k], tinted = wanted === "color", whole = !seen.some(i => /[.,e]/i.test(lines[i]?.[k] ?? ""));
      const nearName = { ...near(k - count), below: at(first * count + k) }, room = wide - 2 - cross;
      sheet.child(cell("table", [x(k) + 1, 2, room, head - 3], names[k], nearName, { size: 13, title: titles[k] }).onPress(edits));
      for (const i of seen) {
        const opens = empty && i === first, text = lines[i]?.[k] ?? "", shade = shadeAt(table, i, k);
        const code = opens ? wide - 25 : tinted ? Math.min(wide - 26, kind === "glass" ? 98 : 80) : wide - 2;
        const rules: Limits = !text || reads(text) !== "number" ? {} : { format: "default", ...whole && { step: 1 } };
        const size = shade ? Math.min(13, (code - 12) / (text.length * 0.64)) : 13, wrong = !!(wanted && text && reads(text) !== wanted);
        sheet.child(cell("table", [x(k) + (tinted ? wide - 1 - code : 1), y(i) + 1, code, pitch - 2], text, {
          ...near(i * count + k), ...rules,
        }, { side, size, wrong }).onPress(edits));
        if (!opens && !tinted) continue;
        const w = wide - code - (opens ? 3 : 5), h = pitch - 6;
        const well = canvas(w, h, p => {
          if (shade) p.show(shade, 0, 0, w, h);
          else if (opens) ["#ff766e", "#66c6ff", "#ffca69"].forEach((tint, n) => p.circle(w / 2 + [-3, 3, 0][n], h / 2 + [2.6, 2.6, -2.6][n], 4, gp.fade(tint, 0.75)));
          else p.rect(1, 1, w - 2, h - 2, { radius: 3, stroke: "#b5b199" });
        });
        const mix = (color: Color) => {
          const [r, g, b, alpha] = color, row = [...lines[i] ?? []], result = [...lines];
          while (row.length < k) row.push("");
          row[k] = gp.hex(Math.round(255 * alpha) < 255 ? color : [r, g, b]).toUpperCase();
          result[i] = row;
          return { ...table, rows: result };
        };
        sheet.child(well.absolute().left(x(k) + (opens ? code + 1 : 3)).top(y(i) + 3).onPress(palette(`color ${i} ${k}`, shade, "table", mix)));
      }
    }
    return plate(sheet);
  },

  description: "Rows typed by hand, as a list of records",
  tags: ["spreadsheet", "sheet", "grid", "rows", "columns", "data", "csv", "cells", "records", "list", "type", "paste", "excel", "colors", "palette"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M2.4 3.2h13.2v11.6H2.4zM2.4 7.2h13.2M2.4 11h13.2M7.2 7.2v7.6"/>
  </svg>`,
  accent: "#9bd3a6",
});
