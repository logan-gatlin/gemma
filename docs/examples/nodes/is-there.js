import { any, boolean, input, output, ui, union, array } from "@gemma/core";

export default {
  name: "Is There",
  description: "Tell whether anything comes in",
  inputs: { value: input(union(any(), array(any())), null, "The value to look for.") },
  outputs: { there: output(boolean(), "True while something comes in.") },
  execute({ inputs }) {
    return { there: inputs.value !== null };
  },
  display({ outputs }) {
    return [
      ui.ports(ui.readout(outputs.there ? "Yes" : "No"), {
        input: "value",
        output: "there",
      }),
    ];
  },
};
