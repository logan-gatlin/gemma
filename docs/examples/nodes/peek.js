import { any, inWords, input, output, ui } from "@gemma/core";

export default {
  name: "Peek",
  description: "Pass a value on and say what kind it is",
  inputs: { value: input(any(), null, "The value to look at.") },
  outputs: ({ shapes }) => ({ value: output(shapes.value, "The same value.") }),
  execute({ forward }) {
    return { value: forward("value") };
  },
  display({ ports }) {
    const { connected, shape } = ports.value;
    const kind = ui.readout(connected ? inWords(shape) : null);
    return [ui.ports(kind, { input: "value", output: "value" })];
  },
};
