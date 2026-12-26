import { array, choice, input, instruments, keysOf, node, output, string, ui } from "@gemma/core";
import { bar, line, slips, tray, width } from "./slips.ts";

const letters = new Intl.Segmenter("en", { granularity: "grapheme" }), example = "A text in parts";
const ways = {
  Lines(text: string) {
    const lines = text.split(/\r\n|\n|\r/);
    if (!lines.at(-1)) lines.pop();
    return lines;
  },
  Words: (text: string) => text.match(/\S+/g) ?? [],
  Letters: (text: string) => Array.from(letters.segment(text), ({ segment }) => segment),
  Mark: (text: string, mark: string | null) => !text ? [] : mark ? text.split(mark) : [text],
};

export default node({
  name: "Split Text", accent: "#8fc7ff",
  description: "Cut a text into a list of its lines, words or letters, or at each mark",
  tags: ["separate", "cut", "comma", "separator", "delimiter", "lines", "words", "letters", "characters", "tokens", "explode", "string", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 6h4.6v6H1.8zM11.6 6h4.6v6h-4.6zM9 2.4v2.4M9 7.8v2.4M9 13.2v2.4"/>
  </svg>`,
  inputs: {
    text: input(string(), null, "The text to cut."),
    mark: input(string(), ",", "The sign to cut at; it is left out."),
  },
  config: { at: "Words" },
  validate: { at: choice(...keysOf(ways)) },
  when: { mark: ({ config }) => config.at === "Mark" },
  outputs: { parts: output(array(string()), "The pieces in order.") },
  execute: ({ inputs: { text, mark }, config: { at } }) => text === null || at === "Mark" && mark === null ? null : { parts: ways[at](text, mark) },
  display({ ports: { text }, outputs }) {
    const { mint, dim } = instruments, preview = !text.connected, words = preview ? example : text.value, parts = preview ? ways.Words(example) : outputs.parts ?? [];
    const face = instruments.face(width, bar + 4 + tray, p => {
      p.well(0, 0, width, bar);
      p.text(words === null ? "—" : line(words.slice(0, 80)), 10, 19.5, preview || words === null ? dim : mint, 13, "start", width - 20);
      slips(p, parts.slice(0, 200), { top: bar + 4, preview, count: parts.length });
    });
    return [
      ui.column([instruments.mount(ui.fixed(width, bar + 4 + tray, face), { text: bar / 2 }, { parts: bar + 4 + tray / 2 }), ui.select("at", { options: keysOf(ways), label: "At", width })], { gap: "normal" }),
      ui.textLine("mark"),
    ];
  },
});
