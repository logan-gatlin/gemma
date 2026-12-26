import { boolean, gp, input, instruments, node, number, output, string, ui, union, type Port, type Table } from "@gemma/core";
import { words } from "./slips.ts";

const blank = /\{(\p{L}(?: ?[\p{L}\p{M}\p{N}_-]){0,40})(?::(0{1,20})(?:\.(0{1,20}))?)?\}/gu;
const line = 19, most = 1200;

interface Part { readonly whole: string; readonly name?: string; readonly places?: number; readonly width?: number }
let recent: (readonly [string, readonly Part[]])[] = [];

function partsOf(text: string) {
  const known = recent.find(([key]) => key === text);
  if (known) return known[1];
  const parts: Part[] = [];
  let from = 0;
  for (const { 0: whole, 1: name, 2: digits = "", 3: places = "", index } of text.matchAll(blank)) {
    parts.push({ whole: text.slice(from, index) }, { whole, name, places: places.length, width: digits.length + (places ? places.length + 1 : 0) });
    from = index + whole.length;
  }
  parts.push({ whole: text.slice(from) });
  recent = [[text, parts], ...recent.slice(0, 7)];
  return parts;
}

const names = (text: string) => [...new Set(partsOf(text).flatMap(({ name }) => name ?? []))];

function written(value: unknown, { places, width }: Part) {
  if (typeof value !== "number" || !width) return words(value);
  const size = Math.abs(value).toFixed(places);
  return (value < 0 && Number(size) ? "-" : "") + size.padStart(width, "0");
}

function pieces(text: string, ports: Table<Port>) {
  const shown: { readonly text: string; readonly blank?: "filled" | "open" }[] = [];
  let room = most;
  for (const part of partsOf(text)) {
    const port = part.name && ports[part.name], known = port && port.connected && port.value !== null;
    const text = (known ? written(port.value, part) : part.whole).slice(0, Math.max(0, room)).toWellFormed();
    if (text) shown.push({ text, ...part.name && { blank: known ? "filled" : "open" } });
    room -= text.length;
  }
  return shown;
}

const help: readonly (readonly [string, string])[] = [
  ["{name}", "Makes a port called name. What arrives there stands in its place"],
  ["{hour:00}", "A number with at least two digits, such as 07"],
  ["{price:0.00}", "A number with two decimals, such as 12.50"],
];

const width = 212, height = 30, x = width / 2;

const clip = () => ui.fixed(width, height, instruments.face(width, height, p => {
  const { draw, line } = p;
  p.wire(`M${x - 17} 14V7q0-5 5-5h24q5 0 5 5v7`, 4.6);
  const plate = (left: number, top: number, w: number, h: number, radius: number) => {
    draw.rect(left, top, w, h, { radius, fill: "#39454a", shadow: p.cast(1.4) });
    draw.rect(left + 0.8, top + 0.8, w - 1.6, h - 1.6, { radius: radius - 0.7, fill: gp.linear("#ffffff", "#8f9b9f") });
  };
  plate(1, 17.2, width - 2, 12.6, 3);
  line(4, 26.4, width - 4, 26.4, "#6b787c", 1);
  line(4, 27.5, width - 4, 27.5, "#eef2f1", 1);
  plate(x - 46, 9, 92, 16, 4.5);
  for (const side of [-1, 1]) p.disc(x + side * 35, 17, 3.6, "steel", { shadow: false });
}));

export default node({
  name: "Text",
  description: "A text that you write. A {name} in it gets a port",
  tags: ["string", "template", "insert", "label", "caption", "message", "number to text", "format", "decimals", "concat"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
    <path d="M4 2h10v1.6H10V15H8V3.6H4Z"/>
  </svg>`,
  config: { text: "" },
  inputs: ({ config }) => Object.fromEntries(names(config.text).map(name =>
    [name, input(union(number(), string(), boolean()), null, "What goes in the place of this name.", { role: "optional" })])),
  outputs: { text: output(string(), "The text with every name filled in.") },
  labels: ({ config }) => ({ inputs: Object.fromEntries(names(config.text).map(name => [name, name])) }),
  execute({ config, inputs, connected }) {
    if (connected.some(name => inputs[name] === null)) return null;
    let text = "";
    for (const part of partsOf(config.text)) text += part.name && connected.includes(part.name) ? written(inputs[part.name], part) : part.whole;
    return { text };
  },
  display({ config: { text }, ports }) {
    const jacks = names(text), { jack } = instruments, rows = Math.max(5, Math.ceil(jack * jacks.length / line)), height = rows * line + 43;
    let paper = ui.textEditor("text", { help, page: {
      sheet: true, rows, hint: "Write text…\n{name} makes a port", ...jacks.length && { shows: pieces(text, ports) } } });
    for (const [i, input] of jacks.entries()) paper = ui.ports(paper, { input, at: (line + jack * i) / height });
    return [ui.column([clip(), ui.ports(paper, { output: "text" })], { gap: "joined" })];
  },
});
