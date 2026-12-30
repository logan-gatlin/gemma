import { all, type Handler, type Range, type Step } from "@gemma/core";
import { controlDrag, atMost, filled, fraction, toward } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, roundUp, steady, travel, words } from "@gemma/ui";

const width = 236, height = 96, edge = 16, room = width - 2 * edge, row = 46, rule = 60, limit = 1_000_000;
const ends = ["from", "to"] as const;
const whole = (count: number) => Math.max(0, Math.floor(count));

function spread(from: number, to: number, count: number) {
  const n = whole(count), last = Math.max(1, n - 1);
  const step = (to - from) / last;
  if (Number.isSafeInteger(step) && step !== 0) return Array.from({ length: n }, (_, i) => i === last ? to : from + i * step);
  return Array.from({ length: n }, (_, i) => toward(from, to, i / last));
}

function scaleOf(from: number, to: number) {
  const span = Math.abs(to - from) || Math.abs(from) || 1;
  const step = roundUp((Number.isFinite(span) ? span / 8 : Math.abs(to / 8 - from / 8)) || span) || span;
  const least = Math.floor(Math.min(from, to) / step) - 1, most = Math.ceil(Math.max(from, to) / step) + 1;
  return { step, least, most, ends: [Math.max(-Number.MAX_VALUE, least * step), Math.min(Number.MAX_VALUE, most * step)] };
}

type Row = {
  /** The first number. */
  from: number | null;
  /** The last number. */
  to: number | null;
  /** How many numbers there are, with both ends. */
  count: Range<0> & Step<1> | null;
};

type Result = {
  /** The numbers in order, evenly spaced. */
  numbers: readonly number[] | null;
};

export default class NumberSeries {
  static meta = {
    name: "Number Series",
    accent: "#8fc7ff",
    description: "Evenly spaced numbers from one end to the other, both ends included",
    tags: ["linspace", "sequence", "steps", "count up", "counting", "index", "indices", "arange", "for loop", "1 2 3", "array", "list", "iterate", "range"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M2.5 13.5h13M2.5 13.5v-3M6.8 13.5v-5M11.2 13.5v-7M15.5 13.5v-9"/>
    </svg>`,
  };
  from = 0;
  to = 10;
  count: Range<0> & Step<1> = 5;

  execute(given: readonly Row[]): Result[] {
    return given.map(row => {
      if (!filled(row)) return { numbers: null };
      const { from, to, count } = row;
      atMost(whole(count), limit, "numbers");
      return { numbers: spread(from, to, count) };
    });
  }

  display({ from, to }: Row) {
    const view = all<NumberSeries>(), { numbers } = view.outputs[view.index] ?? {};
    const ruler = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.rect(4, rule, width - 8, height - rule - 4, { fill: "paper", radius: 2 });
      if (!numbers || from === null || to === null) return p.show(null, 0, 0, width, rule);
      const { step, least, most, ends: limits } = steady(scaleOf(from, to), ({ ends: [low, high] }) => [from, to].every(n => n >= low && n <= high));
      const [low, high] = limits.map((n, i) => travel("end" + i, n)), at = (n: number) => edge + room * fraction(n, low, high);
      if (!(high > low)) return p.show(null, 0, 0, width, rule);
      const labels = Array.from({ length: most - least + 1 }, (_, i) => (least + i) * step).filter(Number.isFinite);
      const wide = (n: number) => 7 * words(n).length + 6;
      const every = Math.ceil(Math.max(...labels.map(wide)) * (most - least) / room);
      for (let i = 0; i <= 5 * (most - least); i++) {
        const value = (least + i / 5) * step, x = at(value);
        if (x < 6 || x > width - 6) continue;
        p.path([[x, rule + 2], [x, rule + (i % 5 ? 7 : 13)]], { stroke: "quiet" });
        if (i % (5 * every) === 0 && Math.min(x, width - x) >= wide(value) / 2) p.show(value, x - wide(value) / 2, rule + 13, wide(value), 18, { size: 12 });
      }
      const n = numbers.length, dots = (n <= 60 ? numbers : Array.from({ length: 60 }, (_, i) => numbers[Math.round(i * (n - 1) / 59)])), span = Math.abs(at(to) - at(from));
      const roomy = n === dots.length && Math.max(...dots.map(wide)) < span / Math.max(1, n - 1);
      p.path([[at(from), row], [at(to), row]], { stroke: "faint", width: 2 });
      if (n > 1 && span >= 18) {
        const way = Math.sign(to - from), x = at(to) + way * 10;
        p.path([[x, row - 4], [x + 4 * way, row], [x, row + 4]], { stroke: "cable", width: 1.6 });
      }
      dots.forEach((value, i) => {
        const x = at(value), w = Math.max(20, wide(value));
        p.path([[x, row], [x, rule - 1]], { stroke: "cable", opacity: 0.45 });
        p.circle(x, row, 3, "cable");
        if (roomy || !i || i === dots.length - 1 && span > w + 8) p.show(value, Math.max(5, Math.min(width - 5 - w, x - w / 2)), span < 18 ? 6 : 11, w, 20, { color: "cable", size: 12 });
      });
      [from, to].forEach((value, i) => {
        const x = at(value), y = span < 18 ? 35 + i * 17 : row, onDrag: Handler = controlDrag(ends[i], ({ dx }) => ({ [ends[i]]: moved(value, dx, high / room - low / room) }));
        p.circle(x, y, 7, { fill: "handle", color: "#ffb45f", onDrag });
        p.circle(x, y, 13, { onDrag, cursor: "ew-resize" });
      });
    }).ports({ output: "numbers", at: row / height });
    return plate(ruler, field("from"), field("to"), field("count", { max: limit }));
  }
}
