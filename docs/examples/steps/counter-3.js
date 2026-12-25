import { boolean, input, number, ui } from "@gemma/core";

export default {
  name: "Counter",
  remembers: true,
  inputs: { add: input(boolean(), null, "Counts one more when this turns on.") },
  outputs: { count: number() },
  execute({ previous, rises, saveState }) {
    const count = (previous?.state ?? 0) + (rises("add") ? 1 : 0);
    saveState(count);
    return { count };
  },
  display: [ui.readout({ output: "count" })],
};
