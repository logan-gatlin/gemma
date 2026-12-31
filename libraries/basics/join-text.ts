import { plugged } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { slips, words } from "./slips.ts";

const example = ["A", "text", "from", "parts"];
const partsOf = (list: readonly unknown[]) => list.flatMap(part => part === null ? [] : words(part));
const joined = (list: readonly unknown[], between: string) => partsOf(list).join(between);

type Row = {
  /** The texts to put together, in order. */
  parts: readonly (number | string | boolean | null)[];
  /** What goes between two parts. */
  mark: string;
};

type Result = {
  /** All parts as one text. */
  text: string;
};

export default class JoinText {
  static meta = {
    name: "Join Text",
    accent: "#8fc7ff",
    description: "Put a list of texts together in one text, with a mark in between",
    tags: ["concatenate", "combine", "glue", "comma", "separator", "string", "delimiter", "lines", "words", "implode", "list"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 6h4.6v6H1.8zM11.6 6h4.6v6h-4.6z"/><path d="M6.4 9h5.2" stroke-width="3"/>
    </svg>`,
  };
  mark = ", ";

  execute({ parts, mark }: Row): Result {
    return { text: joined(parts, mark) };
  }

  display({ parts, mark }: Partial<Row>, output?: Result) {
    const { text } = output ?? {};
    const preview = !plugged("parts"), between = mark ?? "";
    return plate(slips(preview ? joined(example, between) : text, preview ? example : parts, preview, between), field("mark"));
  }
}
