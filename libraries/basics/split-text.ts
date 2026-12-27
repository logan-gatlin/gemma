import { array, choice, input, node, output, string, typeOf, setting } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { slips } from "./slips.ts";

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
  settings: { at: setting(choice(...keysOf(ways)), "Words") },
  inputs: ({ at }) => ({
    text: input(string(), null, "The text to cut."),
    ...at === "Mark" && { mark: input(string(), ",", "The sign to cut at; it is left out.") },
  }),
  outputs: { parts: output(array(string()), "The pieces in order.") },
  execute: ({ text, mark, at }) => text === null || at === "Mark" && mark == null ? null : { parts: ways[at](text, mark ?? null) },
  display({ text, at, mark }, { parts }) {
    const preview = !typeOf("text"), list = preview ? ways[at](example, mark ?? null) : parts;
    return plate(slips(preview ? example : text, list, preview), field("at", { label: "" }), at === "Mark" && field("mark"));
  },
});
