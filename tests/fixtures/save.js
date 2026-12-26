import { number, string, setting } from "@gemma/core";

export default {
  name: "Save text",
  settings: { file: setting(string(), "notes.txt") },
  inputs: { text: string(), save: number() },
  outputs: { saved: number() },
  async execute({ text, save, file }, { save: before }) {
    if (before === undefined || save === before) return;
    await Bun.write(file, text ?? "");
    return { saved: save };
  },
};
