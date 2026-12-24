import { input, number, ui } from "@gemma/core";

export default {
  name: "Metered Gain",
  accent: "#61e3c2",
  inputs: { signal: input(number(), 4), gain: input(number(), 1) },
  outputs: { result: number() },
  execute: ({ inputs }) => ({ result: inputs.signal * inputs.gain }),
  actions: {
    reset: ({ shift }) => ({ gain: shift ? 0 : 1 }),
  },
  display: [
    ui.number("signal", { label: "Signal" }),
    ui.details([
      ui.component("GainStrip", { max: 2 }),
      ui.field(gp.row().justifyCenter().rounded(5).bg("#2d333e")
        .hover({ bg: "#404957" }).active({ bg: "#526377" })
        .cursor("pointer").child("Reset gain").onPress(ui.action("reset"))),
    ], { id: "gain", label: "Gain" }),
  ],
};
