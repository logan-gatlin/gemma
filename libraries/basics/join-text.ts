import { array, boolean, choice, input, instruments, literal, node, number, output, string, ui, union, setting } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { bar, line, slips, tray, width, words } from "./slips.ts";

const marks = { Lines: "\n", Spaces: " ", Mark: null }, example = ["A", "text", "from", "parts"];
const partsOf = (list: readonly unknown[]) => list.filter(part => part !== null).map(words);
const joined = (list: readonly unknown[], between: string) => partsOf(list).join(between);

export default node({
  name: "Join Text", accent: "#8fc7ff",
  description: "Put a list of texts together in one text, with a mark in between",
  tags: ["concatenate", "combine", "glue", "comma", "separator", "string", "delimiter", "lines", "words", "implode", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 6h4.6v6H1.8zM11.6 6h4.6v6h-4.6z"/><path d="M6.4 9h5.2" stroke-width="3"/>
  </svg>`,
  settings: { with: setting(choice(...keysOf(marks)), "Mark") },
  inputs: ({ with: chosen }) => ({
    parts: input(array(union(number(), string(), boolean(), literal(null))), null, "The texts to put together, in order."),
    ...chosen === "Mark" && { mark: input(string(), ", ", "What goes between two parts.") },
  }),
  outputs: { text: output(string(), "All parts as one text.") },
  execute({ inputs: { parts, mark }, config }) {
    const between = marks[config.with] ?? mark;
    return parts === null || between == null ? null : { text: joined(parts, between) };
  },
  display({ ports: { parts, mark }, config, outputs }) {
    const { mint, dim } = instruments, preview = !parts.connected, list = preview ? example : parts.value ?? [], between = marks[config.with] ?? mark?.value ?? "", text = preview ? joined(example, between) : outputs.text ?? null;
    const face = instruments.face(width, bar + 4 + tray, p => {
      slips(p, partsOf(list.slice(0, 200)), { mark: between, preview, count: list.length });
      p.well(0, tray + 4, width, bar);
      p.text(text === null ? "—" : line(text.slice(0, 80)), 10, tray + 23.5, preview || text === null ? dim : mint, 13, "start", width - 20);
    });
    return [
      ui.column([instruments.mount(ui.fixed(width, bar + 4 + tray, face), { parts: tray / 2 }, { text: tray + 4 + bar / 2 }), ui.select("with", { label: "With", width })], { gap: "normal" }),
      ui.textLine("mark"),
    ];
  },
});
