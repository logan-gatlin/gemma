import { all, type Numbers, type Points, type Range, type Seconds, type Step, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, column as stack, field, plate, readout, row } from "@gemma/ui";
import { asClock, clamp, itemOf, kindsOf, momentOf, plugged, rangeOf, typeOf, withFallback, withoutChoice, wrapped } from "@gemma/core/internal.ts";
import { positionOf } from "./elements.ts";
import { runSheet, type Plan } from "./run-sheet.ts";

type Measure = "Order" | "Distance";
type Origin = "First" | "Center" | "Edges" | "Last" | "Item" | "Point";
type Elements = readonly unknown[] | Points<{ order?: number; position?: Numbers }>;
const listed = (elements: Elements): elements is readonly unknown[] => Array.isArray(elements);
interface Task {
  readonly elements: Elements | null;
  readonly delay: number | null;
  readonly each: number | null;
  readonly by: Measure;
  readonly from: Origin;
  readonly item?: number | null;
  readonly position?: Numbers | null;
}

const example = Array.from({ length: 5 }, (_, i) => i);

const orderIn = (element: unknown) => (element as { readonly order?: number | null } | null)?.order;
function orderOf(elements: Elements) {
  if (!listed(elements)) return elements.order;
  if (kindsOf(itemOf(typeOf("list"))).some(({ type, fields }) => type === "any" || fields?.order)
    && elements.some(element => orderIn(element) !== undefined)) return elements.map(element => {
      const order = orderIn(element);
      if (order == null) throw "Some items have no order";
      return order;
    });
}

function positions(elements: Elements) {
  if (listed(elements)) return (i: number) => {
    const at = positionOf(elements[i]);
    if (!at) throw "Some items have no position";
    return at;
  };
  const { position, length } = elements;
  if (!position) throw "Some items have no position";
  const width = position.length / length;
  if (width !== 2 && width !== 3) throw "Some items have no position";
  return (i: number) => {
    const j = i * width;
    return [position[j], position[j + 1], width === 3 ? position[j + 2] : 0];
  };
}

const measure = ({ from, by }: Pick<Task, "by" | "from">) => from === "Point" ? "Distance" : from === "Item" ? "Order" : by;
const defaultDelay = (node: Stagger) => measure(node) === "Distance" ? 0.001 : 0.04;
const index = (item: number, count: number) => clamp(Math.round(item), 0, count - 1);

const steps = {
  Order(elements: Elements, { from, item }: Task) {
    const order = orderOf(elements), last = elements.length - 1;
    const [low, high] = order ? rangeOf(order) : [0, last];
    const at = (i: number) => order ? order[i] : i;
    const origin = from === "Item" ? at(index(item ?? 0, elements.length)) : from === "First" ? low : from === "Last" ? high : low + (high - low) / 2;
    return Array.from({ length: elements.length }, (_, i) => {
      const n = at(i);
      if (!Number.isFinite(n)) throw "Some items have no order";
      return Math.abs(n - origin);
    });
  },
  Distance(elements: Elements, { from, position }: Task) {
    const at = positions(elements), { length } = elements;
    let origin = from === "Point" ? positionOf(position)
      : from === "First" ? at(0) : from === "Last" ? at(length - 1) : null;
    if (!origin) {
      if (from === "Point") throw "Choose a starting position";
      const low = [...at(0)], high = [...low];
      for (let i = 1; i < length; i++) {
        const p = at(i);
        for (let k = 0; k < 3; k++) {
          low[k] = Math.min(low[k], p[k]);
          high[k] = Math.max(high[k], p[k]);
        }
      }
      origin = low.map((n, k) => n + (high[k] - n) / 2);
    }
    const [x, y, z] = origin;
    return Array.from({ length }, (_, i) => {
      const p = at(i);
      const distance = Math.sqrt((p[0] - x) ** 2 + (p[1] - y) ** 2 + (p[2] - z) ** 2);
      if (Number.isNaN(distance)) throw "Some items have no position";
      return distance;
    });
  },
};

function schedule(task: Task, editing = false): Plan | null {
  const { elements, delay, each, from } = task;
  if (elements === null || delay === null || each === null) return null;
  if (!elements.length) return { delays: [], factors: [], length: 0, total: 0 };
  if (from === "Item" && task.item == null || from === "Point" && task.position == null) return null;
  const away = steps[measure(task)](elements, task);
  const [low, high] = rangeOf(away), delays = editing ? new Array<number>(away.length) : away;
  for (let i = 0; i < away.length; i++) delays[i] = delay * (from === "Edges" ? high - away[i] : away[i]);
  const [first, last] = rangeOf(delays);
  const total = last - first + each;
  if (!Number.isFinite(total)) throw "The numbers are too large";
  for (let i = 0; i < delays.length; i++) delays[i] -= first;
  if (!editing) return { delays, factors: [], length: each, total };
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
function timed(key: keyof typeof signs, value: number | null, label?: string) {
  const wired = key === "time" || plugged(key), { bars, mark } = signs[key], { width, height } = rail;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, wired ? "glass" : "paper");
    p.path(bars, { stroke: wired ? "cable" : "#1b9579", width: 4, opacity: 0.6 });
    p.path(mark, { stroke: key === "time" ? "fault" : wired ? "cable" : "bright", width: 1.3 });
    if (key === "time") p.show(value, 40, 0, width - edge - 40, height, asClock({ align: "end", size: 15 }));
    else p.show(value, 40 - edge, 0, width + edge - 40, height, withFallback(value, { type: key, from: value ?? undefined, fill: "#00000000", size: 15 }));
  }).ports({ input: key, label });
}

type Row = {
  /** The moment of the whole run, in seconds, instead of running by itself. @label Elapsed */
  time?: number | null;
  /** The items to start one after another. */
  list: Elements | null;
  /** Pick the first item on the left of the chart, counting from 0. */
  item: Range<0> & Step<1> | null;
  /** The point the wave starts from, in pixels from the middle of the picture. */
  position: Vector2 | Vector3 | null;
  /** Time between starts in seconds, per item in order or per pixel of distance. @label Delay between */
  delay?: Seconds | null;
  /** How long each item takes, in seconds. @label Each lasts */
  each: Seconds<0> | null;
};

type Result = {
  /** How far each item has come, from 0 to 1. */
  progress: readonly (number | null)[] | null;
  /** How long it takes until the last item is done, in seconds. */
  totalDuration: number | null;
};

export default class Stagger {
  static meta = {
    name: "Stagger", accent: "#ffbc73",
    description: "Start each item of a list a little later than the one before it",
    tags: ["cascade", "distance", "origin", "delay", "offset", "sequence", "letters", "text", "reveal", "wave", "ripple", "per element", "animation", "one by one", "letter by letter", "typewriter"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round">
      <path d="M2.6 3.4h6.2M5.9 9h6.2M9.2 14.6h6.2"/>
    </svg>`,
  };
  by: Measure = "Order";
  from: Origin = "First";
  item: Range<0> & Step<1> = 0;
  position: Vector2 | Vector3 = [0, 0, 0];
  delay?: Seconds;
  each: Seconds<0> = 0.3;

  execute(given: readonly Row[]): Result[] {
    const { by, from } = this;
    return given.map((row) => {
      const { delay = defaultDelay(this), each, item, position, list } = row;
      const plan = schedule({ elements: list, delay, each, by, from, item, position });
      if (!plan) return { progress: null, totalDuration: null };
      const { delays, length, total } = plan, elapsed = wrapped(momentOf(row), total + 1, row.time === undefined);
      return { progress: elapsed === null ? null : delays.map(start => progressAt(elapsed, start, length)), totalDuration: total };
    });
  }

  display(given: Row) {
    const { outputs, index: chosen } = all<Stagger>(), current = outputs[chosen]?.progress;
    const { from, by } = this, { time, delay = defaultDelay(this), each, item, position, list } = given, preview = !plugged("list"), elements = preview ? example : list;
    let plan: Plan | null = null;
    try {
      plan = schedule({ elements, delay, each, by, from, item, position }, true);
    } catch {}
    const elapsed = time !== undefined || plan ? wrapped(momentOf(given), plan && plan.total + 1, time === undefined) : null;
    const progress = preview && plan && elapsed !== null
      ? plan.delays.map(start => progressAt(elapsed, start, plan.length)) : current ?? null;
    const readings = stack(
      timed("time", elapsed),
      readout(list?.length ?? null).width(rail.width).height(rail.height).ports({ input: "list" }),
      timed("delay", delay, measure(this) === "Distance" ? "Delay per pixel" : "Delay between"), timed("each", each),
    );
    const picked = from !== "Item" || item == null || !elements?.length ? null : index(item, elements.length);
    const face = plate(
      row(readings, runSheet({ plan, elapsed, progress, delay, preview, picked })),
      from !== "Point" && from !== "Item" && field("by"),
      field("from", by === "Distance" ? withoutChoice("Item") : undefined),
      from === "Item" && field("item", { max: elements?.length ? elements.length - 1 : undefined }),
      from === "Point" && field("position", { step: 1 }),
    );
    if (from !== "Item") face.hide("item");
    if (from !== "Point") face.hide("position");
    return face;
  }
}
