import { any, array, choice, input, instruments, number, ui, union } from "@gemma/core";
import { boundsOf, lengthOf, perElement, positionsOf } from "./elements.js";
import { adjust, runSheet } from "./run-sheet.js";

const measures = ["Order", "Distance"], origins = ["First", "Center", "Edges", "Last"];
const limit = 10_000;

const middle = ([min, max]) => min + (max - min) / 2;
function rangeOf(numbers) {
  let min = Infinity, max = -Infinity;
  for (const n of numbers) {
    min = Math.min(min, n);
    max = Math.max(max, n);
  }
  return [min, max];
}

const steps = {
  Order(elements, from) {
    const own = elements.filter(element => element?.order !== undefined).length;
    if (own && !elements.every(element => Number.isFinite(element?.order))) return "Order missing";
    const order = elements.map(own ? element => element.order : (_, i) => i);
    const range = rangeOf(order), origin = from === "First" ? range[0] : from === "Last" ? range[1] : middle(range);
    return order.map(n => Math.abs(n - origin));
  },
  Distance(elements, from) {
    const places = positionsOf(elements);
    if (!places) return "Position missing";
    const [x, y, z] = from === "First" ? places[0] : from === "Last" ? places.at(-1) : boundsOf(places).map(middle);
    return places.map(at => Math.sqrt((at[0] - x) ** 2 + (at[1] - y) ** 2 + (at[2] - z) ** 2));
  },
};

function listOf(elements) {
  if (typeof elements !== "number") return elements;
  const count = Math.max(0, Math.floor(elements));
  return count > limit ? null : Array.from({ length: count }, (_, i) => i);
}

function schedule({ elements, offset, duration, by, from }, editing = false) {
  if ([elements, offset, duration, by, from].includes(null)) return {};
  const list = listOf(elements);
  if (!list) return { fault: "At most " + limit.toLocaleString("en") };
  if (!list.length) return { delays: [], length: 0, total: 0 };
  const away = steps[by](list, from), count = list.length;
  if (typeof away === "string") return { count, fault: away };
  const far = from === "Edges" ? rangeOf(away)[1] : 0;
  const starts = away.map(n => offset * (from === "Edges" ? far - n : n)), [first, last] = rangeOf(starts);
  const length = Math.max(0, duration), total = last - first + length;
  if (!Number.isFinite(total)) return { count, fault: "Too large" };
  const delays = starts.map(n => n - first);
  if (!editing) return { delays, length, total };
  const [low, high] = rangeOf(away);
  const factors = away.map(n => (from === "Edges") !== (offset < 0)
    ? high - n : n - low);
  if (offset < 0) for (let i = 0; i < factors.length; i++) factors[i] = -factors[i];
  return { delays, factors, length, total };
}

function progressAt(elapsed, delay, length) {
  if (elapsed >= delay + length) return 1;
  return elapsed <= delay ? 0 : Math.min(1, (elapsed - delay) / length);
}

export default {
  name: "Stagger", accent: "#ffbc73",
  description: "Start each element a little later than the one before it",
  tags: ["delay", "cascade", "offset", "sequence", "letters", "text", "reveal", "wave", "ripple", "per element", "animation"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round">
    <path d="M2.6 3.4h6.2M5.9 9h6.2M9.2 14.6h6.2"/>
  </svg>`,
  inputs: {
    elapsed: input(number(), 0),
    elements: input(union(number(), array(any())), 5),
    offset: input(number(), 40),
    duration: input(number(), 300),
    by: input(choice(...measures), "Order"),
    from: input(choice(...origins), "First"),
  },
  outputs: ({ config, shapes, connected }) => ({
    progress: perElement(connected.includes("elements") ? lengthOf(shapes.elements) : listOf(config.elements)?.length ?? 0),
    total: number(),
  }),
  execute({ inputs }) {
    const { delays, length, total = null } = schedule(inputs), { elapsed } = inputs;
    return { progress: !delays || elapsed === null ? null : delays.map(delay => progressAt(elapsed, delay, length)), total };
  },
  actions: { adjust },
  display(context) {
    const { ports } = context;
    const inputs = Object.fromEntries(["elapsed", "elements", "offset", "duration", "by", "from"].map(key => [key, instruments.sample(context, key)]));
    const plan = schedule(inputs, true);
    const sheet = runSheet({ ...plan, elapsed: inputs.elapsed, progress: context.output("progress"), ports });
    const field = (key, label) => {
      const count = key === "elements", width = 100, height = 48;
      const paint = (p, { value, color, entry }) => {
        p.well(0, 0, width, height);
        p.text(10, 17, label, instruments.low, 11, "start");
        p.number(value, { x: 10, y: 32, width: 80, color, compact: true, size: 15, slots: 1,
          format: count ? "integer" : "duration", entry });
      };
      const control = count && ports.elements.connected && typeof inputs.elements !== "number"
        ? ui.fixed(width, height, instruments.face(width, height, p => paint(p, { value: inputs.elements?.length, color: instruments.mint })))
        : instruments.numberFace(context, key, { width, height, inlineEntry: true,
          ...(count ? { format: "integer", min: 0, max: limit } : { format: "duration", ...(key === "duration" && { min: 0 }) }) }, paint);
      return ui.ports(control, { input: key });
    };
    return [
      ui.row([
        ui.column([field("elapsed", "Elapsed"), field("elements", "Elements"), field("offset", "Offset"), field("duration", "Duration")], { gap: "joined" }),
        ui.ports(ui.ports(sheet, { output: "progress", at: runSheet.progress }), { output: "total", at: runSheet.total }),
      ], { gap: "tight" }),
      instruments.bank("by", measures),
      instruments.bank("from", origins),
    ];
  },
};
