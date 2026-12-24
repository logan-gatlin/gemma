import { any, gp, instruments, ui } from "@gemma/core";
import { blockOf, clear, columnsOf, kindOf, recordsOf } from "./formats.js";

const width = 440, gutter = 34, side = 26, head = 28, pitch = 24, rows = 8, most = 4, bar = 14, room = 10_000;
const top = head + 3, glass = rows * pitch, inner = width - gutter - side;

const isPlace = n => Number.isInteger(n) && n >= 0;
const isTexts = list => Array.isArray(list) && list.every(text => typeof text === "string");
const clamp = (n, least, last) => Math.max(least, Math.min(last, n));
const sides = { number: "Right", comma: "Right", truth: "Center" }, numeric = words => sides[kindOf(1, () => words, clear)] === "Right";

function columnAt({ rows }, k) {
  const kind = kindOf(rows.length, i => rows[i][k], clear);
  if (kind !== "text") return { side: sides[kind] };
  const filled = rows.slice(0, 1000).map(row => row[k]).filter(Boolean), numbers = filled.filter(numeric).length;
  return { mixed: numbers > filled.length / 2 };
}

function place({ table: { names, rows: lines }, top, left }) {
  const down = Math.max(0, lines.length + 1 - rows), across = Math.max(0, names.length - most);
  return { down, across, top: Math.min(top, down), left: Math.min(left, across), shown: Math.min(names.length, most) };
}

const crossAt = (x, y) => `M${x - 3} ${y - 3}l6 6M${x + 3} ${y - 3}l-6 6`;

export default {
  name: "Table",
  config: { table: { names: ["Name", "Value"], rows: [] }, top: 0, left: 0 },
  view: ["top", "left"],
  validate: {
    table: table => isTexts(table?.names) && table.names.length > 0 && Array.isArray(table.rows) && table.rows.every(isTexts),
    top: isPlace, left: isPlace,
  },
  outputs: { data: any() },
  execute: ({ config: { table } }) => ({ data: recordsOf(table.names, table.rows, clear) }),
  actions: {
    fill({ config, path, text, gesture }) {
      const [part, ...at] = path, from = part === "names" ? -1 : at[0], left = at.at(-1), now = place(config);
      const show = last => ({ top: from < 0 ? now.top : Math.min(from, Math.max(now.top, last + 1 - rows)), left: clamp(now.left, left + 1 - most, left) });
      if (gesture === "go") return from > config.table.rows.length ? {} : show(from);
      const block = blockOf(text), names = [...config.table.names], lines = [...config.table.rows], end = from + block.length;
      if (from === lines.length && block.every(cells => cells.every(cell => !cell))) return {};
      block.forEach((cells, i) => {
        while (names.length < left + cells.length) names.push("");
        const line = from + i < 0 ? names : [...lines[from + i] ?? []];
        while (line.length < left) line.push("");
        line.splice(left, cells.length, ...cells);
        if (line !== names) lines[from + i] = line;
      });
      if (names.length * lines.length > room && names.length * lines.length > config.table.names.length * config.table.rows.length)
        throw `A table has room for ${room.toLocaleString("en")} cells. Save this as a CSV file and read it with Load.`;
      return { table: { names, rows: lines }, ...show(end) };
    },
    add: ({ config: { table: { names, rows } } }) => ({ table: { names: [...names, ""], rows }, left: Math.max(0, names.length + 1 - most) }),
    row({ config, data }) {
      const { names, rows: lines } = config.table;
      if (data < lines.length) return { table: { names, rows: lines.toSpliced(data, 1) } };
      return { table: { names, rows: [...lines, []] }, top: Math.max(place(config).top, lines.length + 2 - rows) };
    },
    column: ({ config: { table: { names, rows } }, data }) => ({ table: { names: names.toSpliced(data, 1), rows: rows.map(row => row.toSpliced(data, 1)) } }),
    down: ({ start, dy, data }) => ({ top: clamp(Math.round(start.top + dy * (data + rows)), 0, data) }),
    across: ({ start, dx, data }) => ({ left: clamp(Math.round(start.left + dx * (data + most)), 0, data) }),
  },
  display({ config }) {
    const { table } = config, { names, rows: lines } = table, { down, across, top: first, left, shown } = place(config);
    const { mint, low, dim, amber, grid } = instruments, wide = inner / shown, height = top + glass + (across ? bar : 0), titles = columnsOf(names);
    const x = k => gutter + (k - left) * wide, y = i => top + (i - first) * pitch;
    const columns = Array.from({ length: shown }, (_, i) => left + i), seen = Array.from({ length: rows }, (_, i) => first + i).filter(i => i <= lines.length);
    const paper = instruments.face(width, height, p => {
      p.well(0, 0, width, head);
      p.well(0, top, width, glass);
      const plus = (x, y, ink) => p.path(`M${x - 5} ${y}h10M${x} ${y - 5}v10`, ink, 1.8);
      for (let i = 1; i <= Math.min(seen.length, rows - 1); i++) p.line(4, top + i * pitch, width - 4, top + i * pitch, grid, 1);
      for (const k of columns.slice(1)) for (const [from, to] of [[5, head - 5], [top + 4, top + seen.length * pitch - 4]]) p.line(x(k), from, x(k), to, grid, 1);
      for (const i of seen) i < lines.length ? p.text(gutter - 6, y(i) + pitch / 2 + 4, String(i), dim, 11, "end", gutter - 8) : plus(gutter - 11, y(i) + pitch / 2, dim);
      p.note(!lines.length && "Type or paste rows", { y: top + glass / 2 });
      if (names.length > 1) for (const k of columns) p.path(crossAt(x(k) + wide - 10, head / 2), dim, 1.6);
      plus(width - side / 2, head / 2, amber);
      if (down) p.rail(width - 17, top + 6, 8, glass - 12, rows / (lines.length + 1), first / down);
      if (across) p.rail(gutter, height - 9, inner, 8, most / names.length, left / across);
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
    const spot = (element, x, y, w, h) => face.child(element.absolute().left(x).top(y).size(w, h));
    const key = (x, y, w, h, action) => spot(gp.div().rounded(3).hover({ bg: "#ffffff17" }).cursor("pointer").onPress(action), x, y, w, h);
    const cell = (text, path, below, x, y, w, h, ink, side) => spot(gp.text(text).paddingX(6).rounded(3).fontSize(13).color(ink).truncate()
      .style({ text: { line_height: h + "px", ...(side && { text_align: side }) } }).hover({ bg: "#ffffff10" }).edit("table", { path, below, action: "fill" }), x, y, w, h);
    const cross = names.length > 1 ? 18 : 0;
    for (const k of columns) {
      cell(names[k] || titles[k], ["names", k], ["rows", first, k], x(k) + 1, 3, wide - 2 - cross, head - 6, !names[k] ? dim : names[k] === titles[k] ? low : amber);
      if (cross) key(x(k) + wide - 19, 5, 17, head - 10, ui.action("column", k));
    }
    key(width - side + 3, 3, side - 6, head - 6, ui.action("add"));
    const looks = columns.map(k => columnAt(table, k));
    for (const i of seen) {
      const box = [4, y(i) + 2, gutter - 6, pitch - 4], press = ui.action("row", i);
      if (i === lines.length) key(...box, press);
      else spot(gp.canvas(({ draw }) => {
        draw.rect(0, 0, box[2], box[3], { radius: 3, fill: "#2b3d42" });
        draw.path(crossAt(box[2] / 2, box[3] / 2), { stroke: "#ffffff", strokeWidth: 1.6 });
      }, { width: box[2], height: box[3] }).style({ opacity: 0 }).hover({ opacity: 1 }).cursor("pointer").onPress(press), ...box);
      columns.forEach((k, n) => {
        const words = lines[i]?.[k] ?? "", { side, mixed } = looks[n];
        cell(words, ["rows", i, k], ["rows", i + 1, k], x(k) + 1, y(i) + 1, wide - 2, pitch - 2, mixed && !numeric(words) ? amber : mint, side);
      });
    }
    if (down) spot(gp.div().cursor("ns-resize").onDrag(ui.action("down", down)), width - side + 2, top, side - 2, glass);
    if (across) spot(gp.div().cursor("ew-resize").onDrag(ui.action("across", across)), gutter, height - bar, inner, bar);
    return [instruments.mount(ui.fixed(width, height, face), {}, { data: top + glass / 2 })];
  },

  description: "Rows typed by hand, as a list of records",
  tags: ["spreadsheet", "sheet", "grid", "cells", "rows", "columns", "records", "list", "type", "paste", "csv", "excel", "data"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M2.4 3.2h13.2v11.6H2.4zM2.4 7.2h13.2M2.4 11h13.2M7.2 7.2v7.6"/>
  </svg>`,
  accent: "#9bd3a6",
};
