import { number, ui } from "@gemma/core";

export default {
  name: "Counter",
  stateful: true,
  outputs: { count: number() },
  execute({ previous, saveState }) {
    const count = (previous?.state ?? 0) + 1;
    saveState(count);
    return { count };
  },
  display: [ui.readout(ui.output("count"))],
};
