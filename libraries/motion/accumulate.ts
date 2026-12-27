import { boolean, input, node, number, output, optional, delta } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { dashboard } from "./dashboard.ts";

function add(sum: number, rest: number, more: number) {
  const next = sum + more;
  if (!Number.isFinite(next)) return { sum, rest };
  return { sum: next, rest: rest + (Math.abs(sum) >= Math.abs(more) ? sum - next + more : more - next + sum) };
}

export default node({
  name: "Accumulate", accent: "#7bbcff",
  description: "Add up a rate over time. At 1 it counts seconds since Reset",
  tags: ["integrate", "integral", "speed", "velocity", "position", "sum", "total", "distance", "travel", "odometer", "per second", "counter",
    "phase", "stopwatch", "timer", "seconds since", "elapsed", "since", "spin", "rotation speed", "slow motion", "faster", "slower"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.4 11.6a6.8 6.8 0 1 1 13.2 0M9 9.6l3.2-3.4M4 15.5h10"/>
  </svg>`,
  inputs: {
    rate: input(number({ unit: "/s" }), 1, "How much is added in a second."),
    reset: input(optional(boolean()), null, "Goes back to 0 and stays there while this is on."),
  },
  outputs: { total: output(number(), "Everything added so far.") },
  execute({ reset }, { sum = 0, rest = 0, rate: before, reset: held }) {
    if (reset) return { sum: 0, rest: 0, total: 0 };
    const more = held ? 0 : (before ?? 0) * delta(), next = more ? add(sum, rest, more) : { sum, rest };
    return { ...next, total: next.sum + next.rest };
  },
  display: ({ rate, reset }, { total = null }) => plate(field("rate"), dashboard(rate, total, reset)),
});
