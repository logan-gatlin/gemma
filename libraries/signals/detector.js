import { signalUI } from "./display.js";
import { boolean, input, number } from "@gemma/core";

export function detector(name, shape, test, description, icon, edge = "change") {
  return {
    name, description, icon, accent: signalUI.timing, tags: ["edge", "change", "pulse"],
    stateful: true,
    inputs: { value: shape, width: input(number(), 100) },
    validate: { width: n => Number.isFinite(n) && n > 0 },
    outputs: { value: boolean() },
    labels: { inputs: { width: "Pulse length", ...(edge !== "change" && { value: "Signal" }) }, outputs: { value: "Pulse" } },
    execute({ inputs, previous, changed, tick, ticksForMs, saveState, recordTrace }) {
      let until = previous?.state ?? 0;
      if (changed("value") && test(previous.inputs.value, inputs.value)) {
        if (!(inputs.width > 0)) throw RangeError("Pulse width must be positive");
        until = tick + ticksForMs(inputs.width);
        if (!Number.isSafeInteger(until)) throw RangeError("Pulse width exceeds simulation time range");
        saveState(until);
      }
      const high = tick < until;
      if (!previous || changed("value") || previous.outputs.value !== high) recordTrace?.(inputs.value, high);
      return { value: high };
    },
    display: context => signalUI.timingDisplay(context, edge),
  };
}
