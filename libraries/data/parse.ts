import { choiceRows, nodeError, plugged, sourceFile } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { firstRow, formOf, placeOf, read, type Form } from "./formats.ts";
import { page, width } from "./page.ts";
import { measure } from "./records.ts";


const examples = {
  YAML: "city: Oslo\nhours: [9, 12, 15]",
  TOML: 'city = "Oslo"\nhours = [9, 12, 15]',
  Lines: "Oslo\nLima",
  JSON: '{\n  "city": "Oslo",\n  "hours": [9, 12, 15]\n}',
  CSV: "city,rain\nOslo,0.2\nLima,0",
  XML: '<city name="Oslo">\n  <rain>0.2</rain>\n</city>',
};

const tokens = {
  JSON: /(?<name>"(?:[^"\\]|\\.)*"(?=\s*:))|(?<value>"(?:[^"\\]|\\.)*"?|[^\s,:[\]{}"]+)|./gu,
  XML: /(?<name><!--.*?(?:-->|$)|[^\s<>="'/]+(?==)|<[/?!]?[^\s<>="'/]*)|(?<value>"[^"]*"?|'[^']*'?|[^<>="'\s]+(?![^<]*>))|./gu,
};

function inks(line: string, form: Form | undefined, names: { readonly separator?: string; readonly titled: boolean }) {
  const colors = Array<string>(line.length).fill(form ? "faint" : "quiet");
  const paint = (from: number, to: number, color: string) => colors.fill(color, from, to);
  if (form === "CSV") {
    paint(0, line.length, names.titled ? "quiet" : "cable");
    for (let i = 0, quoted = false; i < line.length; i++) {
      if (line[i] === '"') quoted = !quoted;
      if (!quoted && line[i] === names.separator) colors[i] = "faint";
    }
  } else if (form === "JSON" || form === "XML") for (const { index, 0: { length }, groups } of line.matchAll(tokens[form]))
    paint(index, index + length, groups?.name ? "quiet" : groups?.value ? "cable" : "faint");
  return colors;
}

type Row = {
  /** The JSON, CSV or XML text to read. */
  text: string;
};

type Result = {
  /** The values found in the text. */
  data: unknown;
};

export default class Parse {
  static meta = {
    name: "Parse",
    description: "Read structured text or a list of lines into values",
    tags: ["yaml", "toml", "lines", "json", "decode", "csv", "tsv", "xml", "rss", "data", "table", "spreadsheet", "records", "read", "api", "text to number", "import", "weather", "extract", "document"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6.4 2.4C4 2.4 5.4 8 2.4 9c3 1 1.6 6.6 4 6.6M11.6 2.4c2.4 0 1 5.6 4 6.6-3 1-1.6 6.6-4 6.6"/><path d="M7.8 9h2.4"/>
    </svg>`,
    accent: "#9bd3a6",
  };
  form: "Auto" | "JSON" | "CSV" | "XML" | "YAML" | "TOML" | "Lines" = "Auto";
  names: "Auto" | "First row" | "None" = "Auto";

  async execute({ text }: Row): Promise<Result | undefined> {
    if (!text.trim()) return;
    return { data: read(text, this.form, this.names, sourceFile("text")) };
  }

  display({ text: source }: Partial<Row>, output?: Result) {
    const { data } = output ?? {};
    const { form: chosen, names } = this, error = nodeError();
    const preview = !plugged("text"), text = preview ? examples[chosen === "Auto" ? "JSON" : chosen] : (source ?? "").replace(/^\ufeff/, "");
    const form = chosen === "Auto" ? formOf(text, sourceFile("text")) : chosen, csv = form === "CSV" && firstRow(text);
    const titled = csv && (names === "Auto" ? csv.names : names === "First row");
    const filled = !!text.trim(), wrong = filled && !!error, place = wrong && placeOf(error);
    const value = preview ? read(text, chosen, names) : data;
    const paper = page(filled ? text : "", {
      rows: 6, place, preview, wraps: !csv,
      inks: (words, line) => inks(words, form, { separator: csv ? csv.separator : undefined, titled: titled && line === 1 }),
    }, (p, y) => {
      const color = wrong ? "fault" : preview ? "faint" : "cable";
      if (!preview) p.show(wrong || value !== undefined, 6, y, 22, 31, { color });
      if (form) p.show(form, preview ? 11 : 30, y, 52, 31, { align: "start", color: wrong || preview ? color : "quiet", size: 13 });
      const result = place ? "Line " + place.line : wrong ? error : value !== undefined ? measure(value) : "";
      const left = form ? 82 : 30;
      p.show(result, left, y, width - left - 12, 31, { align: "end", color, size: form ? 13 : 12 });
    });
    return plate(paper.ports({ input: "text", at: 0.39 }).ports({ output: "data", at: 0.90 }), field("form", { label: "", ...choiceRows(2) }),
      csv && field("names", { label: "First row", names: ["Auto", "Names", "Values"] }));
  }
}
