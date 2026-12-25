import { any, boolean, input, output, ui } from "@gemma/core";

export default {
  name: "Is There",
  description: "Tell whether anything comes in",
  inputs: { value: input(any(), null, "The value to look for.") },
  outputs: { there: output(boolean(), "True while something comes in.") },
  execute({ inputs }) {
    return { there: inputs.value !== null };
  },
  display({ output }) {
    return [
      ui.ports(ui.readout(output("there") ? "Yes" : "No"), {
        input: "value",
        output: "there",
      }),
    ];
  },
};
