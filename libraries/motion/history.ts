import { any, array, clamp, input, isList, node, number, output, ui } from "@gemma/core";
import { between, filled, media } from "./past.ts";
import { track } from "./track.ts";

const longest = 60, most = 1000, page = 64;

export default node({
  name: "History", accent: "#7bbcff",
  description: "List the values that something had lately, from the oldest to the present one",
  tags: ["past", "trail", "memory", "echo", "record", "buffer", "recent", "samples", "log", "trace", "graph", "ghost", "plot", "chart", "seconds"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 13.6v0M5 9.6v0" stroke-width="1.8"/><path d="M8.4 8.2v0" stroke-width="2.8"/><circle cx="13.6" cy="6" r="2.6"/>
  </svg>`,
  types: {} as { state: { pages: readonly (readonly unknown[])[]; open: readonly unknown[]; same: number; span: number } },
  remembers: true,
  everyTick: true,
  inputs: {
    value: input(any(), null, "The value to remember."),
    duration: input(number(), 1, "How far back the list goes, in seconds."),
    count: input(number(), 10, "How many values the list has, spread evenly over Duration."),
  },
  outputs({ shapes, connected }) {
    if (media(shapes.value)) throw "History keeps numbers, points and texts, not pictures, sounds or meshes";
    return { history: output(array(connected.includes("value") ? shapes.value : any()), "The remembered values, from the oldest to the present one.") };
  },
  execute({ inputs: { value, duration, count }, previous, delta, simulationHz, saveState, rest }) {
    if (value === null) {
      saveState(null);
      rest();
      return null;
    }
    const old = previous?.state ?? { pages: [], open: [], same: 0, span: 0 }, span = duration === null ? old.span : clamp(duration, 0, longest) * simulationHz;
    const room = Math.ceil(span) + 1, ticks = Math.round(delta * simulationHz);
    const pages = [...old.pages], before = old.open[old.open.length - 1], open = [...old.open, ...old.open.length ? filled(before, value, ticks, room) : [], value];
    while (open.length > page) pages.push(open.splice(0, page));
    while (page * (pages.length - 1) + open.length >= room) pages.shift();
    const last = page * pages.length + open.length - 1, same = value === before ? old.same + Math.max(1, ticks) : 1;
    saveState({ pages, open, same, span });
    if (same > last) rest();
    if (duration === null || count === null) return null;
    const past = (tick: number) => pages[Math.floor(tick / page)]?.[tick % page] ?? open[tick - page * pages.length];
    const parts = clamp(Math.floor(count), 1, most) - 1;
    return { history: Array.from({ length: parts + 1 }, (_, i) => {
      const at = Math.max(0, last - (parts && span * (parts - i) / parts)), tick = Math.floor(at);
      return at === tick ? past(tick) : between(past(tick), past(tick + 1), at - tick);
    }) };
  },
  display: context => [
    ui.ports(track(context.outputs.history, isList(context.ports.value.shape ?? any())), { input: "value", output: "history" }),
    ui.number("duration", { format: "duration", min: 0, max: longest }),
    ui.number("count", { format: "integer", min: 1, max: most }),
  ],
});
