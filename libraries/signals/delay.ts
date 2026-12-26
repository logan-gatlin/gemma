import { any, input, node, number, output, ui, union, array, typeOf } from "@gemma/core";
import { hourglass, period } from "./hourglass.ts";

interface Change { readonly tick: number; readonly value: unknown }
type Row = readonly (Change | Row)[];
interface State { readonly rows: readonly Row[]; readonly start: number; readonly end: number }
const empty: State = { rows: [], start: 0, end: 0 }, most = 16;

const oldest = (part: Change | Row): Change => "tick" in part ? part : oldest(part[0]);

function added(rows: readonly Row[], part: Change | Row): readonly Row[] {
  const last = rows.at(-1) ?? [], others = rows.slice(0, -1);
  return last.length < most ? [...others, [...last, part]] : [...added(others, last), [part]];
}

function without([first, ...others]: Row): Row {
  const left = "tick" in first ? [] : without(first);
  return left.length ? [left, ...others] : others;
}

export default node({
  accent: "#ffbc73",
  name: "Delay", description: "Pass every change on after a time",
  tags: ["lag", "wait", "later", "transport", "feedback"],
  types: {} as { state: State | null; report: { readonly start: number; readonly end: number } | null },
  remembers: true,
  everyTick: true,
  inputs: {
    value: input(union(any(), array(any())), null, "The value to delay."),
    delay: input(number({ min: 0, unit: "s" }), 0.1, "How much later it comes out, in seconds."),
  },
  outputs: () => ({ value: output(typeOf("value"), "The value as it was that long ago.") }),
  execute({ inputs: { delay }, previous, forward, changed, tick, simulationHz, ticksFor, saveState, report, rest }) {
    if (delay === null) {
      saveState(null);
      return null;
    }
    let { rows, start, end } = previous?.state ?? empty, result: unknown = previous?.outputs.value ?? null;
    const now = tick / simulationHz, late = ticksFor(delay), value = forward("value");
    if (previous?.state ? changed("value") : value !== null) {
      if (now >= end) start = now;
      rows = added(rows, { tick, value });
    }
    const newest = rows.at(-1)?.at(-1) as Change | undefined;
    if (newest) end = late && start + Math.ceil(((newest.tick + late) / simulationHz - start) / period - 1e-9) * period;
    while (rows.length) {
      const next = oldest(rows[0]);
      if (next.tick + late > tick) break;
      const left = without(rows[0]);
      rows = left.length ? rows.with(0, left) : rows.slice(1);
      result = next.value;
      if (result === true) break;
    }
    saveState({ rows, start, end });
    report(now < end ? { start, end } : null);
    if (!rows.length && now >= end) rest();
    return { value: result };
  },
  display: context => [
    ui.ports(hourglass(context.report), { input: "value", output: "value" }),
    ui.number("delay", { width: 148 }),
  ],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
  </svg>`,
});
