import { input, output, string, ui } from "@gemma/core";

export default {
  name: "Longest Word",
  description: "The longest word of a text",
  inputs: { text: input(string(), "a garden in the rain", "The text to look through.") },
  outputs: { word: output(string(), "The longest word.") },
  execute({ text }) {
    const words = text?.match(/\p{L}+/gu) ?? [];
    const word = words.toSorted((a, b) => b.length - a.length)[0] ?? null;
    return { word, count: words.length };
  },
  display({ outputs }, { count = 0 }) {
    return [
      ui.ports(ui.textLine("text"), { input: "text" }),
      ui.ports(ui.readout(outputs.word), { output: "word" }),
      ui.readout(`${count} words`),
    ];
  },
};
