import { string, ui } from "@gemma/core";

export default {
  name: "Shout",
  inputs: { text: string() },
  outputs: { loud: string() },
  execute({ inputs }) {
    return { loud: inputs.text === null ? null : inputs.text.toUpperCase() };
  },
  display: ({ output }) => [ui.readout(output("loud"))],
};
