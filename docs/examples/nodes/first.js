import { any, array, input, output, typeOf, ui } from "@gemma/core";

export default {
  name: "First",
  description: "The first item of a list",
  inputs: { list: input(array(any()), null, "The list to take from.") },
  outputs: () => ({ item: output(typeOf("list")?.items, "Its first item.") }),
  execute({ inputs }) {
    return { item: inputs.list?.[0] ?? null };
  },
  display({ ports }) {
    const kind = ui.readout(ports.list.shape.items?.type);
    return [ui.ports(kind, { input: "list", output: "item" })];
  },
};
