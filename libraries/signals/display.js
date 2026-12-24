import { instruments, ui } from "@gemma/core";

function timingDisplay(context, mode) {
  const value = context.ports.value.value, result = context.output("value");
  const ends = { input: "value", output: "value" };
  const width = { label: "Output width", compact: true, format: "duration" };
  return [
    ui.ports(instruments.changeScope(context.trace, value, result, mode), ends),
    mode === "change" ? ui.integer("width", { ...width, min: 1 }) : instruments.number(context, "width", { ...width, min: 0.001 }),
  ];
}

export const signalUI = Object.freeze({
  logic: "#c5acff",
  timing: "#ffbc73",
  memory: "#61e3c2",
  timingDisplay,
});
