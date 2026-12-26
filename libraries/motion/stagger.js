import { any, array, choice, input, instruments, lengthOf, momentOf, number, output, rangeOf, ui, wrapped } from "@gemma/core";
import { boundsOf, positionsOf } from "./elements.js";
import { adjust, runSheet } from "./run-sheet.js";

const measures = ["Order", "Distance"], origins = ["First", "Center", "Edges", "Last"];
const example = Array.from({ length: 5 }, (_, i) => i);

const middle = ([min, max]) => min + (max - min) / 2;

const orderOf = elements => elements.some(element => element?.order !== undefined)
  ? elements.map(element => element?.order) : elements.map((_, i) => i);

const steps = {
  Order(elements, from, order = orderOf(elements)) {
    if (!order.every(Number.isFinite)) throw "Some items have no order";
    const range = rangeOf(order), origin = from === "First" ? range[0] : from === "Last" ? range[1] : middle(range);
    return order.map(n => Math.abs(n - origin));
  },
  Distance(elements, from) {
    const places = positionsOf(elements);
    if (!places) throw "Some items have no position";
    const [x, y, z] = from === "First" ? places[0] : from === "Last" ? places.at(-1) : boundsOf(places).map(middle);
    return places.map(at => Math.sqrt((at[0] - x) ** 2 + (at[1] - y) ** 2 + (at[2] - z) ** 2));
  },
};

function schedule({ elements, order, delay, duration, by, from }, editing = false) {
  if ([elements, delay, duration].includes(null)) return {};
  if (!elements.length) return { delays: [], length: 0, total: 0 };
  const away = steps[by](elements, from, order);
  const far = from === "Edges" ? rangeOf(away)[1] : 0;
  const starts = away.map(n => delay * (from === "Edges" ? far - n : n)), [first, last] = rangeOf(starts);
  const length = Math.max(0, duration), total = last - first + length;
  if (!Number.isFinite(total)) throw "The numbers are too large";
  const delays = starts.map(n => n - first);
  if (!editing) return { delays, length, total };
  const [low, high] = rangeOf(away);
  const factors = away.map(n => (from === "Edges") !== (delay < 0)
    ? high - n : n - low);
  if (delay < 0) for (let i = 0; i < factors.length; i++) factors[i] = -factors[i];
  return { delays, factors, length, total };
}

function progressAt(elapsed, start, length) {
  if (elapsed >= start + length) return 1;
  return elapsed <= start ? 0 : Math.min(1, (elapsed - start) / length);
}

export default {
  name: "Stagger", accent: "#ffbc73",
  description: "Start each item of a list a little later than the one before it",
  tags: ["cascade", "delay", "offset", "sequence", "letters", "text", "reveal", "wave", "ripple", "per element", "animation", "one by one", "letter by letter", "typewriter"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round">
    <path d="M2.6 3.4h6.2M5.9 9h6.2M9.2 14.6h6.2"/>
  </svg>`,
  inputs: {
    time: input(number(), null, "The moment of the whole run, in seconds, instead of running by itself.", { role: "optional" }),
    list: input(array(any()), null, "The items to start one after another."),
    delay: input(number(), 0.04, "How much later each item starts than the one before, in seconds."),
    duration: input(number(), 0.3, "How long each item takes, in seconds."),
  },
  config: { by: "Order", from: "First" },
  validate: { by: choice(...measures), from: choice(...origins) },
  outputs: ({ shapes }) => ({
    progress: output(array(number(), lengthOf(shapes.list)), "How far each item has come, from 0 to 1."),
    totalDuration: output(number(), "How long it takes until the last item is done, in seconds."),
  }),
  execute(context) {
    const { inputs, config: { by, from }, connected, column } = context, { delay, duration } = inputs, order = by === "Order" && column("list", "order", "number") || undefined;
    const { delays, length, total = null } = schedule({ elements: order ?? inputs.list, order, delay, duration, by, from });
    const elapsed = delays ? wrapped(momentOf(context), total + 1, !connected.includes("time")) : null;
    return { progress: elapsed === null ? null : delays.map(start => progressAt(elapsed, start, length)), totalDuration: total };
  },
  actions: { adjust },
  display(context) {
    const { ports, config: { by, from } } = context, preview = !ports.list.connected;
    const [delay, duration] = ["delay", "duration"].map(key => instruments.sample(context, key)), elements = preview ? example : ports.list.value;
    const plan = instruments.attempt(() => schedule({ elements, delay, duration, by, from }, true)), { delays, length, total } = plan;
    const { connected } = ports.time, elapsed = connected || delays ? wrapped(momentOf(context), total + 1, !connected) : null;
    const progress = preview && delays && elapsed !== null
      ? delays.map(start => progressAt(elapsed, start, length)) : context.outputs.progress;
    const sheet = runSheet({ ...plan, elapsed, progress, ports, preview, keep: context.keep });
    const window = { width: 92, height: 48 }, seconds = { ...window, format: "duration" };
    return [
      ui.row([
        ui.column([
          ui.ports(ui.readout(elapsed, seconds), { input: "time" }),
          ui.ports(ui.readout(preview ? null : elements?.length, { ...window, format: "integer" }), { input: "list" }),
          ui.number("delay", seconds),
          ui.number("duration", { ...seconds, min: 0 }),
        ], { gap: "joined" }),
        sheet,
      ], { gap: "tight" }),
      ui.select("by", { options: measures }),
      ui.select("from", { options: origins }),
    ];
  },
};
