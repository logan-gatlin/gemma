import { any, choice, gp, instruments, string, ui } from "@gemma/core";
import { firstRow, formOf, forms, placeOf, read } from "./formats.js";
import { measure } from "./records.js";

const width = 264, pitch = 17, rows = 6, step = 7.03, gutter = 34, columns = Math.floor((width - gutter - 8) / step);
const glass = 12 + rows * pitch, height = glass + 32, titles = ["Auto", "First row", "None"];

const examples = {
  JSON: '{\n  "city": "Oslo",\n  "hours": [9, 12, 15]\n}',
  CSV: "city,rain\nOslo,0.2\nLima,0",
  XML: '<city name="Oslo">\n  <rain>0.2</rain>\n</city>',
};

const tokens = {
  JSON: /(?<name>"(?:[^"\\]|\\.)*"(?=\s*:))|(?<value>"(?:[^"\\]|\\.)*"?|[^\s,:[\]{}"]+)|./gu,
  XML: /(?<name><!--.*?(?:-->|$)|[^\s<>="'/]+(?==)|<[/?!]?[^\s<>="'/]*)|(?<value>"[^"]*"?|'[^']*'?|[^<>="'\s]+(?![^<]*>))|./gu,
};

function inks(line, form, names) {
  const { mint, low, dim } = instruments, colors = Array(line.length).fill(form ? dim : low);
  const paint = (from, to, color) => colors.fill(color, from, to);
  if (form === "CSV") {
    paint(0, line.length, names.titled ? low : mint);
    for (let i = 0, quoted = false; i < line.length; i++) {
      if (line[i] === '"') quoted = !quoted;
      if (!quoted && line[i] === names.separator) colors[i] = dim;
    }
  } else if (form) for (const { index, 0: { length }, groups } of line.matchAll(tokens[form]))
    paint(index, index + length, groups.name ? low : groups.value ? mint : dim);
  return colors;
}

function window(text, form, place, names) {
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
    const most = form === "CSV" || end - at < 4 * columns && place ? 1 : rows;
    const words = text.slice(at + skip, Math.min(end, at + skip + columns * most + 1)).replaceAll("\t", " ").replace(/\r$/, "");
    const colors = inks(words, form, { ...names, titled: names?.titled && line === 1 });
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

export default {
  name: "Parse",
  config: { form: "Auto", names: "Auto" },
  validate: { form: choice("Auto", ...forms), names: choice(...titles) },
  inputs: { text: string() },
  outputs: { data: any() },
  execute({ config, inputs: { text } }) {
    return text?.trim() ? { data: read(text, config.form, config.names) } : null;
  },
  actions: {
    title: ({ x }) => ({ names: titles[x < 0.5 ? 2 : 1] }),
  },
  display({ config, ports, output, error }) {
    const preview = !ports.text.connected, text = preview ? examples[config.form] ?? examples.JSON : (ports.text.value ?? "").replace(/^\ufeff/, "");
    const data = preview ? read(text, config.form, config.names) : output("data"), filled = !!text.trim();
    const wrong = filled && !!error, place = wrong && placeOf(error), form = config.form === "Auto" ? formOf(text) : config.form;
    const csv = form === "CSV" ? firstRow(text) : null;
    const titled = csv && (config.names === "Auto" ? csv.names : config.names === "First row");
    const lines = window(text, form, place, csv && { separator: csv.separator, titled });
    const paper = instruments.face(width, height, p => {
      const { mint, low, dim, red } = instruments, middle = (glass + 3 + height) / 2, ink = color => preview || !filled ? dim : color;
      p.well(0, 0, width, glass);
      p.line(gutter - 7, 5, gutter - 7, glass - 5, instruments.grid);
      p.well(0, glass + 3, width, height - glass - 3);
      p.note(!filled && "—", { y: glass / 2 });
      p.lamp(16, middle, wrong || data !== null && !preview, 5, wrong ? red : mint);
      if (form || filled) p.text(30, middle + 4.5, form ?? "—", wrong ? red : ink(low), 13, "start");
      if (place) p.text(width - 10, middle + 4.5, "Line " + place.line, red, 13, "end");
      else if (data !== null) p.text(width - 10, middle + 4.5, measure(data), ink(mint), 13, "end", width - 90);
    });
    const print = instruments.face(width, height, ({ draw, veil }) => {
      const { low, dim, red } = instruments;
      if (filled) lines.forEach(({ number, words, colors, wrong }, i) => {
        const y = 6 + pitch * i;
        if (wrong) draw.rect(5, y, width - 10, pitch, { fill: gp.fade(red, 0.18) });
        if (number) draw.text(gutter - 12, y + pitch - 5, number, { size: Math.min(10, 50 / String(number).length), color: wrong ? red : dim, align: "end" });
        for (let from = 0; from < words.length;) {
          let to = from + 1;
          while (to < words.length && colors[to] === colors[from]) to++;
          if (words.slice(from, to).trim()) draw.text(gutter + step * from, y + pitch - 5, words.slice(from, to), { size: 12, color: wrong && colors[from] === dim ? low : colors[from], align: "start" });
          from = to;
        }
      });
      if (preview) veil({ height: glass });
    }).fontFamily("monospace").absolute().inset(0);
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0)).child(print);
    return [
      instruments.mount(ui.fixed(width, height, face), { text: glass / 2 }, { data: height - 16 }),
      instruments.bank("form", ["Auto", ...forms]),
      ...csv ? [ui.row([ui.legend("Names in the first row"), instruments.bank(ui.action("title"), [false, true], { value: titled, width: 88 })], { justify: "between" })] : [],
    ];
  },

  description: "Read JSON, CSV or XML text into values",
  tags: ["json", "csv", "tsv", "xml", "rss", "data", "table", "spreadsheet", "records", "read", "decode", "import", "api", "weather"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2.4C4 2.4 5.4 8 2.4 9c3 1 1.6 6.6 4 6.6M11.6 2.4c2.4 0 1 5.6 4 6.6-3 1-1.6 6.6-4 6.6"/><path d="M7.8 9h2.4"/>
  </svg>`,
  accent: "#9bd3a6",
};
