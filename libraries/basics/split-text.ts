import { plugged } from "@gemma/core/internal.ts";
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
  Mark: (text: string, mark: string) => !text ? [] : mark ? text.split(mark) : [text],
};

type Row = {
  /** The text to cut. */
  text: string;
  /** The sign to cut at; it is left out. */
  mark?: string;
};

type Result = {
  /** The pieces in order. */
  parts: readonly string[];
};

export default class SplitText {
  static meta = {
    name: "Split Text",
    accent: "#8fc7ff",
    description: "Cut a text into a list of its lines, words or letters, or at each mark",
    tags: ["separate", "cut", "comma", "separator", "delimiter", "lines", "words", "letters", "characters", "tokens", "explode", "string", "list"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 6h4.6v6H1.8zM11.6 6h4.6v6h-4.6zM9 2.4v2.4M9 7.8v2.4M9 13.2v2.4"/>
    </svg>`,
  };
  at: keyof typeof ways = "Words";

  mark = ",";

  execute({ text, mark = this.mark }: Row): Result {
    return { parts: ways[this.at](text, mark) };
  }

  display({ text, mark }: Partial<Row>, output?: Result) {
    const { parts } = output ?? {};
    const { at } = this, preview = !plugged("text"), list = preview ? ways[at](example, mark ?? this.mark) : parts;
    const face = plate(slips(preview ? example : text, list, preview), field("at", { label: "" }), at === "Mark" && field("mark"));
    return at === "Mark" ? face : face.hide("mark");
  }
}
