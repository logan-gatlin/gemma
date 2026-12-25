import { number, ui } from "@gemma/core";

export default {
  name: "Ticks",
  stateful: true,
  outputs: { count: number() },
  execute: ({ tick }) => ({ count: tick }),
  display: ({ output }) => [ui.readout(output("count"))],
};
