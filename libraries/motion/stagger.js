import { any, array, choice, input, instruments, lengthOf, number, ui } from "@gemma/core";
import { boundsOf, positionsOf } from "./elements.js";
import { adjust, runSheet } from "./run-sheet.js";

const measures = ["Order", "Distance"], origins = ["First", "Center", "Edges", "Last"];
const example = Array.from({ length: 5 }, (_, i) => i);

const middle = ([min, max]) => min + (max - min) / 2;
function rangeOf(numbers) {
  let min = Infinity, max = -Infinity;
  for (const n of numbers) {
    min = Math.min(min, n);
    max = Math.max(max, n);
  }
  return [min, max];
}

const orderOf = elements => elements.some(element => element?.order !== undefined)
  ? elements.map(element => element?.order) : elements.map((_, i) => i);

const steps = {
  Order(elements, from, order = orderOf(elements)) {
    if (!order.every(Number.isFinite)) return "No order";
    const range = rangeOf(order), origin = from === "First" ? range[0] : from === "Last" ? range[1] : middle(range);
    return order.map(n => Math.abs(n - origin));
  },
  Distance(elements, from) {
    const places = positionsOf(elements);
    if (!places) return "No position";
    const [x, y, z] = from === "First" ? places[0] : from === "Last" ? places.at(-1) : boundsOf(places).map(middle);
    return places.map(at => Math.sqrt((at[0] - x) ** 2 + (at[1] - y) ** 2 + (at[2] - z) ** 2));
  },
};

function schedule({ elements, order, offset, duration, by, from }, editing = false) {
  if ([elements, offset, duration, by, from].includes(null)) return {};
  if (!elements.length) return { delays: [], length: 0, total: 0 };
  const away = steps[by](elements, from, order), count = elements.length;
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
  description: "Start each item of a list a little later than the one before it",
  tags: ["delay", "cascade", "offset", "sequence", "letters", "text", "reveal", "wave", "ripple", "per element", "animation"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round">
    <path d="M2.6 3.4h6.2M5.9 9h6.2M9.2 14.6h6.2"/>
  </svg>`,
  inputs: {
    elapsed: input(number(), 0),
    elements: array(any()),
    offset: input(number(), 0.04),
    duration: input(number(), 0.3),
    by: input(choice(...measures), "Order"),
    from: input(choice(...origins), "First"),
  },
  outputs: ({ shapes }) => ({ progress: array(number(), lengthOf(shapes.elements)), total: number() }),
  labels: { inputs: { elements: "List", by: "Order by", from: "Start from" } },
  execute({ inputs, column }) {
    const { elapsed, offset, duration, by, from } = inputs, order = by === "Order" && column("elements", "order", "number") || undefined;
    const { delays, length, total = null } = schedule({ elements: order ?? inputs.elements, order, offset, duration, by, from });
    return { progress: !delays || elapsed === null ? null : delays.map(delay => progressAt(elapsed, delay, length)), total };
  },
  actions: { adjust },
  display(context) {
    const { ports } = context, preview = !ports.elements.connected;
    const inputs = Object.fromEntries(["elapsed", "elements", "offset", "duration", "by", "from"].map(key => [key, instruments.sample(context, key)]));
    if (preview) inputs.elements = example;
    const plan = schedule(inputs, true), { delays, length } = plan, { elapsed } = inputs;
    const progress = preview && delays && elapsed !== null
      ? delays.map(delay => progressAt(elapsed, delay, length)) : context.output("progress");
    const sheet = runSheet({ ...plan, elapsed, progress, ports, preview });
    const field = key => {
      const count = key === "elements", width = 92, height = 48;
      const paint = (p, { value, color, entry }) => {
        p.well(0, 0, width, height);
        p.number(value, { x: 8, y: 24, width: 76, color, compact: true, size: 15, slots: 1,
          format: count ? "integer" : "duration", entry });
      };
      const control = count
        ? ui.fixed(width, height, instruments.face(width, height, p =>
          paint(p, { value: preview ? null : inputs.elements?.length, color: instruments.mint })))
        : instruments.numberFace(context, key, { width, height, inlineEntry: true, format: "duration",
          ...(key === "duration" && { min: 0 }) }, paint);
      return ui.ports(control, { input: key });
    };
    return [
      ui.row([
        ui.column(["elapsed", "elements", "offset", "duration"].map(field), { gap: "joined" }),
        sheet,
      ], { gap: "tight" }),
      instruments.bank("by", measures),
      instruments.bank("from", origins, { width: 424 }),
    ];
  },
};
