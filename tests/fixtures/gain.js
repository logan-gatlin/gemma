import { input, number, ui } from "@gemma/core";

const max = 2, accent = "#61e3c2";
const strip = ({ ports, config }) => {
  const gain = ports.gain.connected ? ports.gain.value : config.gain;
  const meter = gp.canvas(({ draw, width, height }) => {
    draw.rect(0, 0, width, height, { radius: 5, fill: "#171b22" });
    if (typeof gain === "number") {
      const fraction = Math.max(0, Math.min(1, gain / max));
      draw.rect(0, 0, width * fraction, height, { radius: 5, fill: accent });
    }
  })
    .cursor("ew-resize")
    .onDrag(ui.slide("gain", { min: 0, max, step: 0.05 }));

  return ui.column([
    ui.ports(ui.field(meter), { input: "gain" }),
    ui.readout({ output: "result" }, { label: "Result" }),
  ]);
};

export default {
  name: "Metered Gain",
  accent,
  inputs: { signal: input(number(), 4), gain: input(number(), 1) },
  outputs: { result: number() },
  execute: ({ inputs }) => ({ result: inputs.signal * inputs.gain }),
  actions: {
    reset: ({ shift }) => ({ gain: shift ? 0 : 1 }),
  },
  display: context => [
    ui.number("signal", { label: "Signal" }),
    ui.column([
      strip(context),
      ui.field(gp.row().justifyCenter().rounded(5).bg("#2d333e")
        .hover(look => look.bg("#404957")).active(look => look.bg("#526377"))
        .cursor("pointer").child("Reset gain").onPress(ui.action("reset"))),
    ]),
  ],
};
