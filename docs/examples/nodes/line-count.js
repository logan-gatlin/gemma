import { readFile } from "node:fs/promises";
import { input, number, output, string, ui } from "@gemma/core";
import { watchFile } from "@gemma/core/internal.ts";

export default {
  name: "Line Count",
  description: "How many lines a text file has",
  accent: "#9bd3a6",
  inputs: { file: input(string(), "", "The path of the text file.") },
  outputs: { lines: output(number(), "How many lines it has.") },
  async execute({ file }) {
    if (!file) return null;
    const path = watchFile(file);
    try {
      const text = await readFile(path, "utf8");
      return { lines: text.trimEnd().split("\n").length };
    } catch {
      throw `This file can't be read: ${file}`;
    }
  },
  display({ outputs }) {
    const texts = { filters: [["Texts", ["txt", "md", "csv"]]] };
    return [
      ui.textLine("file", { press: ui.file("file", texts) }),
      ui.ports(ui.readout(outputs.lines ?? "—"), { output: "lines" }),
    ];
  },
};
