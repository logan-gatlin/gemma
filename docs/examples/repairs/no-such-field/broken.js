import { number, ui } from "@gemma/core";

export default {
  name: "Ticks",
  acent: "#7bbcff",
  outputs: { count: number() },
  execute: () => ({ count: performance.now() / 1000 }),
  display: ({ outputs }) => [ui.readout(outputs.count)],
};
