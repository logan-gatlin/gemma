import { any, choice, gp, input, instruments, node, output, string, ui } from "@gemma/core";
import { firstRow, formOf, forms, placeOf, read, type Form } from "./formats.ts";
import { heightOf, linesOf, print, sheet, width } from "./page.ts";
import { measure } from "./records.ts";

const rows = 6, glass = heightOf(rows), height = glass + 32, titles = ["Auto", "First row", "None"] as const;

const examples = {
  JSON: '{\n  "city": "Oslo",\n  "hours": [9, 12, 15]\n}',
  CSV: "city,rain\nOslo,0.2\nLima,0",
  XML: '<city name="Oslo">\n  <rain>0.2</rain>\n</city>',
};

const tokens = {
  JSON: /(?<name>"(?:[^"\\]|\\.)*"(?=\s*:))|(?<value>"(?:[^"\\]|\\.)*"?|[^\s,:[\]{}"]+)|./gu,
  XML: /(?<name><!--.*?(?:-->|$)|[^\s<>="'/]+(?==)|<[/?!]?[^\s<>="'/]*)|(?<value>"[^"]*"?|'[^']*'?|[^<>="'\s]+(?![^<]*>))|./gu,
};

function inks(line: string, form: Form | undefined, names: { readonly separator?: string; readonly titled: boolean }) {
  const { mint, low, dim } = instruments, colors = Array<string>(line.length).fill(form ? dim : low);
  const paint = (from: number, to: number, color: string) => colors.fill(color, from, to);
  if (form === "CSV") {
    paint(0, line.length, names.titled ? low : mint);
    for (let i = 0, quoted = false; i < line.length; i++) {
      if (line[i] === '"') quoted = !quoted;
      if (!quoted && line[i] === names.separator) colors[i] = dim;
    }
  } else if (form) for (const { index, 0: { length }, groups } of line.matchAll(tokens[form]))
    paint(index, index + length, groups?.name ? low : groups?.value ? mint : dim);
  return colors;
}

export default node({
  name: "Parse",
  config: { form: "Auto", names: "Auto" },
  validate: { form: choice("Auto", ...forms), names: choice(...titles) },
  inputs: { text: input(string(), null, "The JSON, CSV or XML text to read.") },
  outputs: { data: output(any(), "The values found in the text.") },
  heavy: 200_000,
  execute({ config, inputs: { text } }) {
    return text?.trim() ? { data: read(text, config.form, config.names) } : null;
  },
  actions: {
    title: ({ data }) => ({ names: data ? "First row" : "None" }),
  },
  display({ config, ports, outputs, error }) {
    const preview = !ports.text.connected, text = preview ? examples[config.form === "Auto" ? "JSON" : config.form] : (ports.text.value ?? "").replace(/^\ufeff/, "");
    const data = preview ? read(text, config.form, config.names) : outputs.data, filled = !!text.trim();
    const wrong = filled && !!error, place = wrong && placeOf(error), form = config.form === "Auto" ? formOf(text) : config.form;
    const csv = form === "CSV" ? firstRow(text) : null;
    const titled = !!csv && (config.names === "Auto" ? csv.names : config.names === "First row");
    const lines = filled ? linesOf(text, { rows, place, wraps: form !== "CSV",
      inks: (words, line) => inks(words, form, { separator: csv?.separator, titled: titled && line === 1 }) }) : [];
    const paper = instruments.face(width, height, p => {
      const { mint, low, dim, red } = instruments, middle = (glass + 3 + height) / 2, ink = (color: string) => preview || !filled ? dim : color;
      sheet(p, rows, !filled);
      p.well(0, glass + 3, width, height - glass - 3);
      if (!preview) p.lamp(wrong || data !== null, 16, middle, 5, wrong ? red : mint);
      if (form || filled) p.text(form ?? "—", preview ? 12 : 30, middle + 4.5, wrong ? red : ink(low), 13, "start");
      if (place) p.text("Line " + place.line, width - 10, middle + 4.5, red, 13, "end");
      else if (data !== null) p.text(measure(data), width - 10, middle + 4.5, ink(mint), 13, "end", width - 90);
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0)).child(print(lines, height, preview && glass));
    return [
      instruments.mount(ui.fixed(width, height, face), { text: glass / 2 }, { data: height - 16 }),
      ui.select("form", { options: ["Auto", ...forms] }),
      ui.select("names", { label: "First row", labels: ["Values", "Names"], from: titled, action: "title", unused: !csv }),
    ];
  },

  description: "Read JSON, CSV or XML text into values",
  tags: ["json", "decode", "csv", "tsv", "xml", "rss", "data", "table", "spreadsheet", "records", "read", "api", "text to number", "import", "weather", "extract", "document"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2.4C4 2.4 5.4 8 2.4 9c3 1 1.6 6.6 4 6.6M11.6 2.4c2.4 0 1 5.6 4 6.6-3 1-1.6 6.6-4 6.6"/><path d="M7.8 9h2.4"/>
  </svg>`,
  accent: "#9bd3a6",
});
