import { signalUI } from "./display.js";
import { boolean, input, number } from "@gemma/core";

export function detector(name, shape, fires, description, icon, edge = "change") {
  return {
    name, description, icon, accent: signalUI.timing, tags: ["edge", "change", "pulse"],
    stateful: true,
    inputs: { value: shape, duration: input(number(), 0.1) },
    outputs: { value: boolean() },
    labels: { inputs: edge === "change" ? {} : { value: "Signal" }, outputs: { value: "Pulse" } },
    execute(context) {
      const { inputs, previous, changed, tick, ticksFor, saveState, recordTrace, rest } = context;
      let until = previous?.state ?? 0;
      if (inputs.duration !== null && fires(context)) {
        until = tick + Math.max(1, ticksFor(inputs.duration));
        saveState(until);
      }
      const high = tick < until;
      if (!high) rest();
      if (!previous || changed("value") || previous.outputs.value !== high) recordTrace?.(inputs.value, high);
      return { value: high };
    },
    display: context => signalUI.timingDisplay(context, edge),
  };
}
