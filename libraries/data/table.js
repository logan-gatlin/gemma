import { any, array, boolean, clamp, color, gp, instruments, literal, number, string, struct, ui, union } from "@gemma/core";
import { blockOf, clear, columnsOf, kindOf, recordsOf } from "./formats.js";

const width = 440, gutter = 48, side = 26, head = 28, pitch = 24, rows = 8, most = 4, bar = 14, room = 10_000;
const page = rows * pitch, inner = width - gutter - side;

const isPlace = n => Number.isInteger(n) && n >= 0;
const isTexts = list => Array.isArray(list) && list.every(text => typeof text === "string");
const sides = { number: "Right", comma: "Right", truth: "Center" };
const types = { number: number(), comma: number(), truth: boolean(), color: color(3), glass: color(4), text: string() };

const reads = words => {
  const kind = kindOf(1, () => words, clear, true);
  return kind === "comma" ? "number" : kind;
};

function columnAt(rows, k) {
  const kind = kindOf(rows.length, i => rows[i][k], clear, true), side = sides[kind], gaps = rows.some(row => !row[k]);
  if (kind === "color") return { kind: rows.some(row => [5, 9].includes(row[k]?.length)) ? "glass" : kind, wanted: kind, gaps };
  if (kind !== "text") return { kind, side, gaps };
  const found = Map.groupBy(rows.map(row => row[k]).filter(Boolean).map(reads), kind => kind), count = found.values().reduce((sum, { length }) => sum + length, 0);
  const [wanted] = [...found].find(([, { length }]) => length > count / 2) ?? [];
  return { kind, gaps, empty: !count, loose: found.size > 1 || !count, wanted: wanted === kind ? undefined : wanted };
}

const typeOf = ({ kind, gaps, loose }) => loose ? any() : gaps ? union(types[kind], literal(null)) : types[kind];

const known = new WeakMap();
function columnsIn(table) {
  if (!known.has(table)) known.set(table, table.names.map((_, k) => columnAt(table.rows, k)));
  return known.get(table);
}

const shadeAt = ({ rows }, i, k) => {
  const words = rows[i]?.[k];
  return words && reads(words) === "color" ? instruments.readHex(words) : null;
};

function place({ table: { names, rows: lines }, top, left }) {
  const down = Math.max(0, lines.length + 1 - rows), across = Math.max(0, names.length - most);
  return { down, across, top: Math.min(top, down), left: Math.min(left, across), shown: Math.min(names.length, most) };
}

export default {
  name: "Table",
  config: { table: { names: ["Name", "Value"], rows: [] }, top: 0, left: 0 },
  view: ["top", "left"],
  validate: {
    table: table => isTexts(table?.names) && table.names.length > 0 && Array.isArray(table.rows) && table.rows.every(isTexts),
    top: isPlace, left: isPlace,
  },
  outputs({ config: { table } }) {
    const titles = columnsOf(table.names);
    return { data: array(struct(Object.fromEntries(columnsIn(table).map((column, k) => [titles[k], typeOf(column)])))) };
  },
  execute: ({ config: { table } }) => ({ data: recordsOf(table.names, table.rows, columnsIn(table).map(({ kind }) => kind)) }),
  actions: {
    mix(event) {
      const { config: { table }, data: { at: [i, k], part } } = event, [r, g, b, a = 1] = instruments.turnedColor(({ table }) => shadeAt(table, i, k), event, part);
      const rows = [...table.rows], line = [...rows[i] ?? []], shade = gp.hex(Math.round(255 * a) < 255 ? [r, g, b, a] : [r, g, b]);
      while (line.length < k) line.push("");
      line[k] = shade.toUpperCase();
      rows[i] = line;
      return { table: { ...table, rows } };
    },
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
    down: ({ start, dy, data }) => ({ top: clamp(Math.round(start.top + dy * (data + rows) / page), 0, data) }),
    across: ({ start, dx, data }) => ({ left: clamp(Math.round(start.left + dx * (data + most) / inner), 0, data) }),
  },
  display({ config }) {
    const { table } = config, { names, rows: lines } = table, { down, across, top: first, left, shown } = place(config);
    const { ink, legend, odd } = instruments, wide = inner / shown, height = head + page + (across ? bar : 0), titles = columnsOf(names), size = 13;
    const x = k => gutter + (k - left) * wide, y = i => head + (i - first) * pitch;
    const columns = Array.from({ length: shown }, (_, i) => left + i), seen = Array.from({ length: rows }, (_, i) => first + i).filter(i => i <= lines.length);
    const end = head + seen.length * pitch, cross = names.length > 1 ? 18 : 0, looks = columnsIn(table);
    const cells = seen.flatMap(i => columns.map(k => {
      const { kind, wanted, empty, side } = looks[k], tinted = wanted === "color", opens = empty && i === seen[0], words = lines[i]?.[k] ?? "";
      const code = opens ? wide - 22 : tinted ? Math.min(wide - 24, kind === "glass" ? 98 : 80) : wide - 2;
      return {
        i, k, code, words, side, opens, shade: shadeAt(table, i, k), wrong: wanted && words && reads(words) !== wanted, from: tinted ? wide - 1 - code : 1,
        well: (opens || tinted) && [x(k) + (opens ? code + 1 : 3), y(i) + 3, wide - code - (opens ? 3 : 5), pitch - 6],
      };
    }));
    const sheet = instruments.ledger({ binding: "table", action: "fill" }, width, height, {
      strip: [2, 2, width - 4, head - 2],
      rules: [head, ...seen.map(i => y(i) + pitch)].map(y => [2, y, width - (y === head ? 2 : side), y]).concat([...columns.map(x), width - side].map(x => [x, 2, x, end])),
      paint(p) {
        for (const i of seen) {
          const middle = y(i) + pitch / 2;
          if (i === lines.length) p.plus(11, middle, ink);
          else {
            p.cross(11, middle, legend);
            p.text(gutter - 5, middle + 4, String(i), legend, 11, "end");
          }
        }
        p.note(!lines.length && "Type or paste rows", { y: head + page / 2, color: legend });
        if (cross) for (const k of columns) p.cross(x(k) + wide - 10, head / 2 + 1, legend);
        p.plus(width - side / 2, head / 2 + 1, ink);
        const rails = ["#ddd7c4", "#8c9694"];
        if (down) p.rail(width - 17, head + 6, 8, page - 12, rows / (lines.length + 1), first / down, rails);
        if (across) p.rail(gutter, height - 11, inner, 8, most / names.length, left / across, rails);
        for (const { i, well, shade, opens } of cells) {
          if (!well) continue;
          const [x, y, w, h] = well;
          if (shade) p.swatch(shade, x, y, w, h);
          else if (opens) for (const [n, tint] of ["#ff766e", "#66c6ff", "#ffca69"].entries()) p.draw.circle(x + w / 2 + [-3, 3, 0][n], y + h / 2 + [2.6, 2.6, -2.6][n], 3.8, { fill: gp.fade(tint, 0.75) });
          else p.draw.rect(x + 0.5, y + 0.5, w - 1, h - 1, { radius: 3, stroke: i < lines.length ? "#a9a48f" : "#cbc6b2", strokeWidth: 1 });
        }
      },
    });
    for (const k of columns) {
      sheet.name([x(k) + 1, 2, wide - 2 - cross, head - 3], names[k], titles[k], { path: ["names", k], below: ["rows", first, k] }, { size });
      if (cross) sheet.key([x(k) + wide - 19, 4, 17, head - 7], ui.action("column", k));
    }
    sheet.key([width - side + 3, 4, side - 6, head - 7], ui.action("add"));
    for (const i of seen) sheet.key([3, y(i) + 2, i === lines.length ? gutter - 5 : 17, pitch - 4], ui.action("row", i));
    for (const { i, k, from, code, words, side, wrong, shade, well } of cells) {
      const letters = shade ? Math.min(size, (code - 18) / instruments.measure(words)) : size;
      sheet.cell([x(k) + from, y(i) + 1, code, pitch - 2], words, { path: ["rows", i, k], below: ["rows", i + 1, k] }, { size: letters, side, color: wrong ? odd : ink });
      if (well) sheet.key(well, ui.open(`color ${i} ${k}`, instruments.colorPicker(shade, part => ui.action("mix", { at: [i, k], part }), { alpha: true })));
    }
    if (down) sheet.put(gp.div().cursor("ns-resize").onDrag(ui.action("down", down)), width - side + 2, head, side - 2, page);
    if (across) sheet.put(gp.div().cursor("ew-resize").onDrag(ui.action("across", across)), gutter, height - bar, inner, bar);
    return [instruments.mount(ui.fixed(width, height, sheet.whole), {}, { data: head + page / 2 })];
  },

  description: "Rows typed by hand, as a list of records",
  tags: ["spreadsheet", "sheet", "grid", "cells", "rows", "columns", "records", "list", "type", "paste", "csv", "excel", "data", "colors", "palette"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M2.4 3.2h13.2v11.6H2.4zM2.4 7.2h13.2M2.4 11h13.2M7.2 7.2v7.6"/>
  </svg>`,
  accent: "#9bd3a6",
};
