import { boolean, input, instruments, node, number, output, ui } from "@gemma/core";
import { dashboard } from "./dashboard.ts";

function add({ sum, rest }: { sum: number; rest: number }, rate: number) {
  const next = sum + rate;
  if (!Number.isFinite(next)) return { sum, rest };
  return { sum: next, rest: rest + (Math.abs(sum) >= Math.abs(rate) ? sum - next + rate : rate - next + sum) };
}

export default node({
  name: "Accumulate", accent: "#7bbcff",
  description: "Add up a rate over time. At 1 it counts seconds since Reset",
  tags: ["integrate", "integral", "speed", "velocity", "position", "sum", "total", "distance", "travel", "odometer", "per second", "counter",
    "phase", "stopwatch", "timer", "seconds since", "elapsed", "since", "spin", "rotation speed", "slow motion", "faster", "slower"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.4 11.6a6.8 6.8 0 1 1 13.2 0M9 9.6l3.2-3.4M4 15.5h10"/>
  </svg>`,
  types: {} as { state: { sum: number; rest: number; rate: number } },
  remembers: true,
  everyTick: true,
  inputs: {
    rate: input(number(), 1, "How much is added in a second."),
    reset: input(boolean(), null, "Goes back to 0 and stays there while this is on.", { role: "optional" }),
  },
  outputs: { total: output(number(), "Everything added so far.") },
  execute({ inputs: { rate, reset }, previous, delta, simulationHz, saveState, rest }) {
    if (reset || !rate) rest();
    let { rate: before, ...state } = previous?.state ?? { sum: 0, rest: 0, rate: 0 };
    if (reset || previous?.inputs.reset) state = { sum: 0, rest: 0 };
    else if (previous) state = add(state, before * Math.round(delta * simulationHz));
    saveState({ ...state, rate: rate ?? 0 });
    return { total: (state.sum + state.rest) / simulationHz };
  },
  display: context => [ui.number("rate", { unit: "/s" }), dashboard(instruments.sample(context, "rate"), context.outputs.total)],
});
