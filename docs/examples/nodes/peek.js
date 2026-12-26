import { any, array, input, output, typeOf, ui, union } from "@gemma/core";
import { forward } from "@gemma/core/internal.ts";

export default {
  name: "Peek",
  description: "Pass a value on and say what kind it is",
  inputs: { value: input(union(any(), array(any())), null, "The value to look at.") },
  outputs: () => ({ value: output(typeOf("value"), "The same value.") }),
  execute() {
    return { value: forward("value") };
  },
  display({ ports }) {
    const { connected, shape } = ports.value;
    const kind = ui.readout(connected ? shape.name ?? shape.type : null);
    return [ui.ports(kind, { input: "value", output: "value" })];
  },
};
