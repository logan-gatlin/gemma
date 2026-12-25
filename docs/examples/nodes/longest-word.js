import { input, output, string, ui } from "@gemma/core";

export default {
  name: "Longest Word",
  description: "The longest word of a text",
  inputs: { text: input(string(), "a garden in the rain", "The text to look through.") },
  outputs: { word: output(string(), "The longest word.") },
  execute({ inputs, report }) {
    const words = inputs.text?.match(/\p{L}+/gu) ?? [];
    report({ count: words.length });
    if (!words.length) return null;
    return { word: words.reduce((best, word) => (word.length > best.length ? word : best)) };
  },
  display({ output, report }) {
    return [
      ui.ports(ui.textLine("text"), { input: "text" }),
      ui.ports(ui.readout(output("word")), { output: "word" }),
      ui.readout(report && `${report.count} words`),
    ];
  },
};
