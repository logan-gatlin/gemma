import { any, array, choice, input, node, number, output, type Numbers, setting, optional, typeOf, union, vector } from "@gemma/core";
import { canvas, column as stack, field, plate, readout, row } from "@gemma/ui";
import { asClock, clamp, forward, itemOf, kindsOf, lengthOf, momentOf, rangeOf, wrapped, column } from "@gemma/core/internal.ts";
import { boundsOf, positionOf, positionsOf } from "./elements.ts";
import { runSheet, type Plan } from "./run-sheet.ts";

const measures = ["Order", "Distance"] as const, origins = ["First", "Center", "Edges", "Last", "Item", "Point"] as const;
type Order = readonly (number | null | undefined)[];
type Origin = typeof origins[number];
interface Task {
  readonly elements: readonly unknown[] | null;
  readonly order?: Order;
  readonly delay: number | null;
  readonly each: number | null;
  readonly by: typeof measures[number];
  readonly from: Origin;
  readonly item?: number | null;
  readonly position?: Numbers | null;
}

const example = Array.from({ length: 5 }, (_, i) => i);

const middle = ([min, max]: Numbers) => min + (max - min) / 2;

const orderIn = (element: unknown) => (element as { readonly order?: number | null } | null)?.order;
const isOrdered = () => kindsOf(itemOf(typeOf("list"))).some(({ type, fields }) => type === "any" || fields?.order);
const orderOf = (elements: readonly unknown[]): Order => isOrdered() && elements.some(element => orderIn(element) !== undefined)
  ? elements.map(orderIn) : Array.from({ length: elements.length }, (_, i) => i);

const isCounted = (by: Task["by"]) => by === "Order" && !isOrdered();

const measure = ({ from, by }: Pick<Task, "by" | "from">) => from === "Point" ? "Distance" : from === "Item" ? "Order" : by;
const index = (item: number, count: number) => clamp(Math.round(item), 0, count - 1);

const steps = {
  Order(elements: readonly unknown[], { from, item, order = orderOf(elements) }: Task) {
    if (!order.every((n): n is number => Number.isFinite(n))) throw "Some items have no order";
    const range = rangeOf(order), origin = from === "Item" ? order[index(item ?? 0, order.length)] : from === "First" ? range[0] : from === "Last" ? range[1] : middle(range);
    return order.map(n => Math.abs(n - origin));
  },
  Distance(elements: readonly unknown[], { from, position }: Task) {
    const places = positionsOf(elements);
    if (!places) throw "Some items have no position";
    const origin = from === "Point" ? positionOf(position)
      : from === "First" ? places[0] : from === "Last" ? places[places.length - 1] : boundsOf(places).map(middle);
    if (!origin) throw "Choose a starting position";
    const [x, y, z] = origin;
    return places.map(at => Math.sqrt((at[0] - x) ** 2 + (at[1] - y) ** 2 + (at[2] - z) ** 2));
  },
};

function schedule(task: Task, editing = false): Plan | null {
  const { elements, delay, each, from } = task;
  if (elements === null || delay === null || each === null) return null;
  if (!elements.length) return { delays: [], factors: [], length: 0, total: 0 };
  if (from === "Item" && task.item == null || from === "Point" && task.position == null) return null;
  const away = steps[measure(task)](elements, task);
  const far = from === "Edges" ? rangeOf(away)[1] : 0;
  const starts = away.map(n => delay * (from === "Edges" ? far - n : n)), [first, last] = rangeOf(starts);
  const total = last - first + each;
  if (!Number.isFinite(total)) throw "The numbers are too large";
  const delays = starts.map(n => n - first);
  if (!editing) return { delays, factors: [], length: each, total };
  const [low, high] = rangeOf(away);
  const factors = away.map(n => (from === "Edges") !== (delay < 0)
    ? high - n : n - low);
  if (delay < 0) for (let i = 0; i < factors.length; i++) factors[i] = -factors[i];
  return { delays, factors, length: each, total };
}

function progressAt(elapsed: number, start: number, length: number) {
  if (elapsed >= start + length) return 1;
  return elapsed <= start ? 0 : Math.min(1, (elapsed - start) / length);
}

const rail = { width: 104, height: 41 }, edge = 10;
const signs = {
  time: { bars: "M12 11.5h7M12 20.5h20M12 29.5h7", mark: "M23 7.5v26" },
  delay: { bars: "M12 11.5h9M24 20.5h8", mark: "M10.5 16v17M22.5 25v8M11.5 29.5h10M14 27l-2.5 2.5l2.5 2.5M19 27l2.5 2.5l-2.5 2.5" },
  each: { bars: "M12 13.5h20", mark: "M10.5 19v12M33.5 19v12M11.5 26h21M14 23.5l-2.5 2.5l2.5 2.5M30 23.5l2.5 2.5l-2.5 2.5" },
};
function timed(key: keyof typeof signs, value: number | null) {
  const wired = key === "time" || !!typeOf(key), { bars, mark } = signs[key], { width, height } = rail;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, wired ? "glass" : "paper");
    p.path(bars, { stroke: wired ? "cable" : "#1b9579", width: 4, opacity: 0.6 });
    p.path(mark, { stroke: key === "time" ? "fault" : wired ? "cable" : "bright", width: 1.3 });
    if (key === "time") p.show(value, 40, 0, width - edge - 40, height, asClock({ align: "end", size: 15 }));
    else p.show(value, 40 - edge, 0, width + edge - 40, height, { type: key, fill: "#00000000", size: 15 });
  }).ports({ input: key });
}

export default node({
  name: "Stagger", accent: "#ffbc73",
  description: "Start each item of a list a little later than the one before it",
  tags: ["cascade", "distance", "origin", "delay", "offset", "sequence", "letters", "text", "reveal", "wave", "ripple", "per element", "animation", "one by one", "letter by letter", "typewriter"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round">
    <path d="M2.6 3.4h6.2M5.9 9h6.2M9.2 14.6h6.2"/>
  </svg>`,
  settings: ({ by }) => ({
    by: setting(choice(...measures), "Order"),
    from: setting(choice(...origins.filter(origin => by !== "Distance" || origin !== "Item")), "First"),
  }),
  inputs: ({ by, from }) => ({
    time: input(optional(number()), null, "The moment of the whole run, in seconds, instead of running by itself.", { label: "Elapsed" }),
    list: input(array(any()), null, "The items to start one after another."),
    ...from === "Item" && by === "Order" && { item: input(number({ min: 0, step: 1 }), 0, "Pick the first item on the left of the chart, counting from 0.") },
    ...from === "Point" && { position: input(union(vector(2), vector(3)), [0, 0, 0], "The point the wave starts from, in pixels from the middle of the picture.") },
    delay: measure({ from, by }) === "Distance"
      ? input(number({ unit: "s" }), 0.001, "How much later an item starts for each pixel it lies further away, in seconds.", { label: "Delay per pixel" })
      : input(number({ unit: "s" }), 0.04, "Time between starts in seconds, such as Tempo’s Beat Duration or frames divided by the film rate.", { label: "Delay between" }),
    each: input(number({ min: 0, unit: "s" }), 0.3, "How long each item takes, in seconds.", { label: "Each lasts" }),
  }),
  outputs: () => ({
    progress: output(array(number(), lengthOf(typeOf("list"))), "How far each item has come, from 0 to 1."),
    totalDuration: output(number(), "How long it takes until the last item is done, in seconds."),
  }),
  execute(given) {
    const { delay, each, from, item, position } = given, by = measure(given), order = by === "Order" && column("list", "order", "number") || undefined;
    const plan = schedule({ elements: order ?? (isCounted(by) ? forward<Task["elements"]>("list") : given.list), order, delay, each, by, from, item, position });
    if (!plan) return null;
    const { delays, length, total } = plan, elapsed = wrapped(momentOf(given), total + 1, given.time === undefined);
    return { progress: elapsed === null ? null : Float64Array.from(delays, start => progressAt(elapsed, start, length)) as unknown as Numbers, totalDuration: total };
  },
  display(given, last) {
    const { time, delay, each, from, item, position } = given, by = measure(given), preview = !typeOf("list"), list = isCounted(by) && last.progress || given.list, elements = preview ? example : list;
    let plan: Plan | null = null;
    try {
      plan = schedule({ elements, delay, each, by, from, item, position }, true);
    } catch {}
    const elapsed = time !== undefined || plan ? wrapped(momentOf(given), plan && plan.total + 1, time === undefined) : null;
    const progress = preview && plan && elapsed !== null
      ? plan.delays.map(start => progressAt(elapsed, start, plan.length)) : last.progress ?? null;
    const readings = stack(
      timed("time", elapsed),
      readout(list?.length ?? null).width(rail.width).height(rail.height).ports({ input: "list" }),
      timed("delay", delay), timed("each", each),
    );
    const picked = from !== "Item" || item == null || !elements?.length ? null : index(item, elements.length);
    return plate(
      row(readings, runSheet({ plan, elapsed, progress, delay, preview, picked })),
      from !== "Point" && from !== "Item" && field("by"), field("from"),
      from === "Item" && field("item", { max: elements?.length ? elements.length - 1 : undefined }),
      from === "Point" && field("position", { step: 1 }),
    );
  },
});
