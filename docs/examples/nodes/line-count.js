import { readFile } from "node:fs/promises";
import { endings, fileFault, input, number, output, string, ui } from "@gemma/core";

export default {
  name: "Line Count",
  description: "How many lines a text file has",
  accent: "#9bd3a6",
  inputs: { file: input(string(), "", "The path of the text file.") },
  outputs: { lines: output(number(), "How many lines it has.") },
  async execute({ inputs: { file }, watchFile }) {
    if (!file) return null;
    const path = watchFile(file);
    try {
      const text = await readFile(path, "utf8");
      return { lines: text.trimEnd().split("\n").length };
    } catch (error) {
      throw fileFault(error, file);
    }
  },
  display({ output }) {
    const texts = { filters: [["Texts", endings.Texts]] };
    return [
      ui.textLine("file", { press: ui.file("file", texts) }),
      ui.ports(ui.readout(output("lines") ?? "—"), { output: "lines" }),
    ];
  },
};
