import { any, array, inWords, input, itemOf, output, ui } from "@gemma/core";

export default {
  name: "First",
  description: "The first item of a list",
  inputs: { list: input(array(any()), null, "The list to take from.") },
  outputs: ({ shapes }) => ({ item: output(itemOf(shapes.list), "Its first item.") }),
  execute({ inputs }) {
    return { item: inputs.list?.[0] ?? null };
  },
  display({ ports }) {
    const kind = ui.readout(inWords(itemOf(ports.list.shape)));
    return [ui.ports(kind, { input: "list", output: "item" })];
  },
};
