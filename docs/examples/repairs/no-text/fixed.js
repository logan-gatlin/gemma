import { string, ui } from "@gemma/core";

export default {
  name: "Shout",
  inputs: { text: string() },
  outputs: { loud: string() },
  execute({ text }) {
    return { loud: text === null ? null : text.toUpperCase() };
  },
  display: ({ outputs }) => [ui.readout(outputs.loud)],
};
