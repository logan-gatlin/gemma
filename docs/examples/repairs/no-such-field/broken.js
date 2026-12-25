import { number, ui } from "@gemma/core";

export default {
  name: "Ticks",
  evryTick: true,
  outputs: { count: number() },
  execute: ({ tick }) => ({ count: tick }),
  display: ({ outputs }) => [ui.readout(outputs.count)],
};
