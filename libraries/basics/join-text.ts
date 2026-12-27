import { array, boolean, input, node, number, output, string, typeOf, union } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { slips, words } from "./slips.ts";

const example = ["A", "text", "from", "parts"];
const partsOf = (list: readonly unknown[]) => list.filter(part => part !== null).map(words);
const joined = (list: readonly unknown[], between: string) => partsOf(list).join(between);

export default node({
  name: "Join Text", accent: "#8fc7ff",
  description: "Put a list of texts together in one text, with a mark in between",
  tags: ["concatenate", "combine", "glue", "comma", "separator", "string", "delimiter", "lines", "words", "implode", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 6h4.6v6H1.8zM11.6 6h4.6v6h-4.6z"/><path d="M6.4 9h5.2" stroke-width="3"/>
  </svg>`,
  inputs: {
    parts: input(array(union(number(), string(), boolean())), null, "The texts to put together, in order."),
    mark: input(string(), ", ", "What goes between two parts."),
  },
  outputs: { text: output(string(), "All parts as one text.") },
  execute({ parts, mark }) {
    return parts === null || mark === null ? null : { text: joined(parts, mark) };
  },
  display({ parts, mark }, { text }) {
    const preview = !typeOf("parts"), between = mark ?? "";
    return plate(slips(preview ? joined(example, between) : text, preview ? example : parts, preview, between), field("mark"));
  },
});
