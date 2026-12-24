import { instruments, ui } from "@gemma/core";

function timingDisplay(context, mode) {
  const value = context.ports.value.value, result = context.output("value");
  const ends = { input: "value", output: "value" };
  return [
    ui.ports(instruments.changeScope(context.trace, value, result, mode), ends),
    instruments.number(context, "duration", { format: "duration", min: 0.001 }),
  ];
}

export const signalUI = Object.freeze({
  logic: "#c5acff",
  timing: "#ffbc73",
  memory: "#61e3c2",
  timingDisplay,
});
