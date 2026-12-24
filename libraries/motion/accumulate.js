import { boolean, number, role } from "@gemma/core";
import { dashboard } from "./dashboard.js";

function add({ sum, rest }, rate) {
  const next = sum + rate;
  if (!Number.isFinite(next)) return { sum, rest };
  return { sum: next, rest: rest + (Math.abs(sum) >= Math.abs(rate) ? sum - next + rate : rate - next + sum) };
}

export default {
  name: "Accumulate", accent: "#7bbcff",
  description: "Add up a rate over time, such as a speed to a distance",
  tags: ["integrate", "integral", "speed", "velocity", "position", "distance", "sum", "total", "travel", "odometer", "per second", "counter", "phase"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.4 11.6a6.8 6.8 0 1 1 13.2 0M9 9.6l3.2-3.4M4 15.5h10"/>
  </svg>`,
  stateful: true,
  inputs: { rate: number(), reset: role("optional", boolean()) },
  outputs: { value: number() },
  labels: { outputs: { value: "Total" } },
  execute({ inputs: { rate, reset }, previous, delta, simulationHz, saveState, rest }) {
    if (reset || !rate) rest();
    let state = previous?.state ?? { sum: 0, rest: 0 };
    if (reset || previous?.inputs.reset) state = { sum: 0, rest: 0 };
    else if (previous) state = add(state, (previous.inputs.rate ?? 0) * Math.round(delta * simulationHz));
    saveState(state);
    return { value: (state.sum + state.rest) / simulationHz };
  },
  display: context => [dashboard(context.ports.rate.value, context.output("value"))],
};
