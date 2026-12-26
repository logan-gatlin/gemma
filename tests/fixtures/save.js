import { number, string, setting } from "@gemma/core";

export default {
  name: "Save text",
  remembers: true,
  settings: { file: setting(string(), "notes.txt") },
  inputs: { text: string(), save: number() },
  outputs: { saved: number() },
  async execute({ inputs, config, previous, changed }) {
    if (!changed("save")) return previous?.outputs ?? null;
    await Bun.write(config.file, inputs.text ?? "");
    return { saved: inputs.save };
  },
};
