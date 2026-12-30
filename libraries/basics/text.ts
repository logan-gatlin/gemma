import { gp, type Several } from "@gemma/core";
import { clipboard, internal, plugged } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { words } from "./slips.ts";

type Row = {
  /** What goes in the place of this name. */
  _parts: Several<string | number | boolean | null>;
};

type Result = {
  /** The text with every name filled in. */
  text: string | null;
};

const blank = /\{(\p{L}(?: ?[\p{L}\p{M}\p{N}_-]){0,40})(?::(0{1,20})(?:\.(0{1,20}))?)?\}/gu;
const line = 19, jack = 47, most = 1200;

interface Part { readonly whole: string; readonly name?: string; readonly slot?: number; readonly places?: number; readonly width?: number }
interface Pattern { readonly text: string; readonly parts: readonly Part[]; readonly names: readonly string[] }
let recent: Pattern[] = [];

function partsOf(text: string) {
  const known = recent.find(pattern => pattern.text === text);
  if (known) return known;
  const parts: Part[] = [], slots = new Map<string, number>();
  let from = 0;
  for (const { 0: whole, 1: name, 2: digits = "", 3: places = "", index } of text.matchAll(blank)) {
    if (!slots.has(name)) slots.set(name, slots.size);
    parts.push({ whole: text.slice(from, index) }, { whole, name, slot: slots.get(name), places: places.length, width: digits.length + (places ? places.length + 1 : 0) });
    from = index + whole.length;
  }
  parts.push({ whole: text.slice(from) });
  const pattern = { text, parts, names: [...slots.keys()] };
  recent = [pattern, ...recent.slice(0, 7)];
  return pattern;
}

const port = (name: string) => name === "text" ? "{text}" : name;

function written(value: unknown, { places, width }: Part) {
  if (typeof value !== "number" || !width) return words(value);
  const size = Math.abs(value).toFixed(places);
  return (value < 0 && Number(size) ? "-" : "") + size.padStart(width, "0");
}

function pieces(parts: readonly Part[], values: Row["_parts"]) {
  const shown: { readonly text: string; readonly blank?: "filled" | "open" }[] = [];
  let room = most;
  for (const part of parts) {
    const value = part.slot === undefined ? undefined : values[part.slot], known = value != null;
    const text = (known ? written(value, part) : part.whole).slice(0, Math.max(0, room)).toWellFormed();
    if (text) shown.push({ text, ...part.name && { blank: known ? "filled" : "open" } });
    room -= text.length;
    if (!room) break;
  }
  return shown;
}

const help: readonly (readonly [string, string])[] = [
  ["{name}", "Makes a port called name. What arrives there stands in its place"],
  ["{hour:00}", "A number with at least two digits, such as 07"],
  ["{price:0.00}", "A number with two decimals, such as 12.50"],
];

const width = 212, height = 30, x = width / 2;

const clip = () => canvas(width, height, p => {
  p.path(`M${x - 17} 14V7q0-5 5-5h24q5 0 5 5v7`, { stroke: "steel", width: 4.6 });
  p.rect(1, 17, width - 2, 13, { fill: "steel", radius: 3, lift: 1.5 });
  p.path([[4, 27], [width - 4, 27]], { stroke: "#6b787c" });
  p.rect(x - 46, 9, 92, 16, { fill: "steel", radius: 4, lift: 1.5 });
  for (const side of [-1, 1]) p.circle(x + side * 35, 17, 3.6, "steel");
});

export default class Text {
  static meta = {
    name: "Text",
    description: "A text that you write. A {name} in it gets a port",
    tags: ["string", "template", "insert", "label", "caption", "message", "number to text", "format", "decimals", "concat"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
      <path d="M4 2h10v1.6H10V15H8V3.6H4Z"/>
    </svg>`,
  };
  static [internal] = {
    rows({ text }: Text) {
      return { _parts: partsOf(text).names.map(label => ({ key: port(label), label })) };
    },
  };
  text = "";

  execute(given: readonly Row[]): Result[] {
    const { parts, names } = partsOf(this.text), wired = names.map(name => plugged(port(name)));
    return given.map(({ _parts }) => {
      let text = "";
      for (const part of parts) {
        const value = part.slot === undefined || !wired[part.slot] ? undefined : _parts[part.slot];
        if (value === null) return { text: null };
        text += value === undefined ? part.whole : written(value, part);
      }
      return { text };
    });
  }

  display({ _parts }: Row) {
    const { parts, names: jacks } = partsOf(this.text);
    const rows = Math.max(5, Math.ceil(jack * jacks.length / line)), height = rows * line + 43;
    const paper = field("text", clipboard({ rows, hint: "Write text…", help, label: "" }, jacks.length ? pieces(parts, _parts) : [])).ports({ output: "text" });
    jacks.forEach((name, i) => paper.ports({ input: port(name), at: (line + jack * i) / height }));
    return plate(gp.div().id("text").width(width).children([clip(), paper]));
  }
}
