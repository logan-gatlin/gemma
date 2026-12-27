import { any, input, node, number, output, union, array, typeOf } from "@gemma/core";
import { forward } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { hourglass, period } from "./hourglass.ts";

interface Change { readonly at: number; readonly value: unknown }
type Row = readonly (Change | Row)[];
interface Memory { readonly value?: unknown; readonly came?: unknown; readonly rows?: readonly Row[]; readonly flow?: { readonly start: number; readonly end: number } | null }
const most = 16, near = 1e-9;

const isRow = (part: Change | Row): part is Row => Array.isArray(part);
const oldest = (part: Change | Row): Change => isRow(part) ? oldest(part[0]) : part;

function added(rows: readonly Row[], part: Change | Row): readonly Row[] {
  const last = rows.at(-1) ?? [], others = rows.slice(0, -1);
  return last.length < most ? [...others, [...last, part]] : [...added(others, last), [part]];
}

function without([first, ...others]: Row): Row {
  const left = isRow(first) ? without(first) : [];
  return left.length ? [left, ...others] : others;
}

export default node({
  accent: "#ffbc73",
  name: "Delay", description: "Pass every change on after a time",
  tags: ["lag", "wait", "later", "transport", "feedback"],
  inputs: {
    value: input(union(any(), array(any())), null, "The value to delay."),
    delay: input(number({ min: 0, unit: "s" }), 0.1, "How much later it comes out, in seconds."),
  },
  outputs: () => ({ value: output(typeOf("value"), "The value as it was that long ago.") }),
  execute({ delay }, { value: held = null, came = null, rows = [], flow = null }: Memory) {
    if (delay === null) return { value: null, came: null, rows: [], flow: null };
    const value = forward("value");
    if (value === came && !flow) return;
    const now = performance.now() / 1000, start = flow && now < flow.end ? flow.start : now;
    let left = value === came ? rows : added(rows, { at: now, value }), result = held;
    const newest = left.at(-1)?.at(-1) as Change | undefined;
    const end = newest ? start + Math.ceil((newest.at + delay - start) / period - near) * period : flow?.end ?? now;
    while (left.length) {
      const next = oldest(left[0]);
      if (next.at + delay > now + near) break;
      const others = without(left[0]);
      left = others.length ? left.with(0, others) : left.slice(1);
      result = next.value;
      if (result === true) break;
    }
    return { value: result, came: value, rows: left, flow: left.length || now < end ? { start, end } : null };
  },
  display: (_, { flow = null }) => plate(hourglass(flow).ports({ input: "value", output: "value" }), field("delay").width(148)),
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
  </svg>`,
});
