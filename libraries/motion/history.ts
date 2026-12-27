import { any, array, input, node, number, output, union, typeOf, delta } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { isList } from "@gemma/core/internal.ts";
import { between, media } from "./past.ts";
import { track } from "./track.ts";

const longest = 60, most = 1000, page = 64, near = 1e-9;
type Sample = readonly [at: number, value: unknown];
interface Past { readonly value?: unknown; readonly pages?: readonly (readonly Sample[])[]; readonly open?: readonly Sample[]; readonly reach?: number; readonly seen?: number }

function sampler(pages: readonly (readonly Sample[])[], open: readonly Sample[]) {
  const at = (i: number) => pages[Math.floor(i / page)]?.[i % page] ?? open[i - page * pages.length], count = page * pages.length + open.length;
  return (time: number) => {
    let low = 0, high = count - 1;
    while (low < high) {
      const middle = Math.ceil((low + high) / 2);
      if (at(middle)[0] <= time + near) low = middle;
      else high = middle - 1;
    }
    const [from, value] = at(low), [to, next] = at(Math.min(low + 1, count - 1)), part = (time - from) / (to - from);
    return part > 1e-6 && part < 1 ? between(value, next, part) : value;
  };
}

export default node({
  name: "History", accent: "#7bbcff",
  description: "List the values that something had lately, from the oldest to the present one",
  tags: ["past", "trail", "memory", "echo", "record", "buffer", "recent", "samples", "log", "trace", "graph", "ghost", "plot", "chart", "seconds"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 13.6v0M5 9.6v0" stroke-width="1.8"/><path d="M8.4 8.2v0" stroke-width="2.8"/><circle cx="13.6" cy="6" r="2.6"/>
  </svg>`,
  inputs: {
    value: input(union(any(), array(any())), null, "The value to remember."),
    back: input(number({ min: 0, max: longest, unit: "s" }), 1, "How far back the list goes, in seconds."),
    count: input(number({ min: 1, max: most, step: 1 }), 10, "How many values the list has, spread evenly over Back."),
  },
  outputs() {
    if (media(typeOf("value"))) throw "History keeps numbers, points and texts, not pictures, sounds or meshes";
    return { history: output(array(typeOf("value") ?? any()), "The remembered values, from the oldest to the present one.") };
  },
  execute({ value, back, count }, { value: before, pages = [], open = [], reach = 0, seen = 0 }: Past) {
    if (value === null) return { history: null, pages: [], open: [] };
    const span = back ?? reach, newest = open.at(-1), same = !!newest && value === before;
    const now = same && seen - newest[0] >= span ? seen : performance.now() / 1000;
    let all = pages, last = open;
    if (!same) {
      const still = now - delta();
      last = [...newest && newest[0] === now ? open.slice(0, -1) : open, ...newest && before != null && still > newest[0] + near && still < now ? [[still, before] as const] : [], [now, value]];
      if (last.length > page) [all, last] = [[...all, last.slice(0, page)], last.slice(page)];
    }
    while (all.length && (all[1] ?? last)[0][0] <= now - span) all = all.slice(1);
    const at = sampler(all, last), parts = Math.floor(count ?? 1) - 1;
    return {
      history: back === null || count === null ? null : Array.from({ length: parts + 1 }, (_, i) => at(now - (parts && span * (parts - i) / parts))),
      pages: all, open: last, reach: span, seen: now,
    };
  },
  display: (_, { history = null }) => plate(
    track(history, isList(typeOf("value"))).ports({ input: "value", output: "history" }),
    field("back"), field("count"),
  ),
});
