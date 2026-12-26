import { array, gp, input, instruments, node, number, output, ui, type Face, typeOf } from "@gemma/core";
import { atMost, filled } from "@gemma/core/internal.ts";

const width = 236, height = 96, edge = 16, room = width - 2 * edge, row = 46, rule = 60, limit = 1_000_000;
const ends = ["from", "to"] as const;
const whole = (count: number) => Math.max(0, Math.floor(count));

function spread(from: number, to: number, count: number) {
  const n = whole(count), last = n - 1;
  return Array.from({ length: n }, (_, i) => i && i === last ? to : from + (i && (to - from) * (i / last)));
}

function scaleOf(from: number, to: number) {
  const span = Math.abs(to - from) || Math.abs(from) || 1, step = gp.roundUp(span / 8);
  const least = Math.floor(Math.min(from, to) / step) - 1, most = Math.ceil(Math.max(from, to) / step) + 1;
  return { step, least, most, ends: [least * step, most * step] };
}

interface Ruling { readonly locked: readonly boolean[]; readonly keep: Face["keep"]; readonly fault: string | null }
function ruler(from: number | null, to: number | null, count: number | null, { locked, keep, fault }: Ruling) {
  const { mint, amber, dim, paper, measure, numberText, travel } = instruments;
  const scale = !fault && from !== null && to !== null && count !== null && [from, to, count, to - from].every(Number.isFinite) && keep(scaleOf(from, to), ({ ends: [low, high] }) => [from, to].every(n => n >= low && n <= high));
  const [low, high] = scale ? scale.ends.map((n, i) => travel("end" + i, n)) : [0, 1], at = (n: number) => edge + room * (n - low) / (high - low);
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.draw.rect(4, rule, width - 8, height - rule - 4, { radius: 2, fill: paper });
    if (fault) return instruments.complain(p, fault, width, rule);
    if (!scale) return p.note("—", { y: row - 12 });
    const { step, least, most } = scale, mark = "#47463c", within = (x: number, reach: number) => x > reach && x < width - reach;
    let ticks = "";
    for (let i = 5 * least; i <= 5 * most; i++) {
      const x = gp.round(at(i * step / 5));
      if (within(x, 6)) ticks += `M${x} ${rule}v${i % 5 ? 6 : 12}`;
    }
    p.path(ticks, mark, 1);
    const write = (n: number) => numberText(n, { digits: 4 }), wide = (text: string) => 12 * measure(text);
    const numbers = Array.from({ length: most - least + 1 }, (_, i) => write((least + i) * step));
    const every = Math.ceil((Math.max(...numbers.map(wide)) + 6) * (most - least) / room);
    numbers.forEach((text, i) => {
      const x = at((least + i) * step);
      if (i % every === 0 && within(x, wide(text) / 2 + 5)) p.text(text, x, height - 11, mark, 12);
    });
    const n = whole(count), [first, last] = [from, to].map(at);
    p.line(first, row, last, row, dim, 2);
    const shown = Math.min(n, 60), dots = spread(from, to, shown), texts = dots.map(write), pitch = Math.abs(last - first) / Math.max(1, n - 1);
    const roomy = n === shown && Math.max(...texts.map(wide)) + 8 < pitch;
    dots.forEach((value, i) => {
      const x = at(value), side = wide(texts[i]) / 2 + 8;
      p.line(x, row, x, rule - 1, mint + "70", 1);
      p.draw.circle(x, row, 3, { fill: mint });
      if (roomy || !i || i === shown - 1 && Math.abs(last - first) > 2 * side) p.text(texts[i], Math.max(side, Math.min(width - side, x)), 26, mint, 12);
    });
    [first, last].forEach((x, i) => {
      p.bead(x, row, 6.5, locked[i], amber);
      if (!locked[i]) p.ways(x, row, 6.5, amber);
    });
  });
  const board = gp.div().sizeFull().relative().child(face);
  if (scale) board.children([from, to].map((value, i) => instruments.grip([at(value), row], !locked[i] && "pull", ends[i]).cursor("ew-resize")));
  return ui.fixed(width, height, board);
}

export default node({
  name: "Number Series", accent: "#8fc7ff",
  description: "Evenly spaced numbers from one end to the other, both ends included",
  tags: ["linspace", "sequence", "steps", "count up", "counting", "index", "indices", "arange", "for loop", "1 2 3", "array", "list", "iterate", "range"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2.5 13.5h13M2.5 13.5v-3M6.8 13.5v-5M11.2 13.5v-7M15.5 13.5v-9"/>
  </svg>`,
  types: {} as { data: { pull: "from" | "to" } },
  inputs: {
    from: input(number(), 0, "The first number."),
    to: input(number(), 10, "The last number."),
    count: input(number({ min: 0, step: 1 }), 5, "How many numbers there are, with both ends."),
  },
  outputs: ({ count }) => ({
    numbers: output(array(number(), typeOf("count") ? undefined : whole(count)), "The numbers in order, evenly spaced."),
  }),
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { from, to, count } = inputs;
    atMost(whole(count), limit, "numbers");
    if (!Number.isFinite(to - from)) throw "The numbers are too large";
    return { numbers: spread(from, to, count) };
  },
  actions: {
    pull({ start, dx, moved, data: name }) {
      if (!filled(start)) return {};
      const [low, high] = scaleOf(start.from, start.to).ends;
      return { [name]: moved(start[name], dx, (high - low) / room) };
    },
  },
  display(context) {
    const { from, to, count } = instruments.samples(context, [...ends, "count"]);
    return [
      ui.ports(ruler(from, to, count, { locked: ends.map(key => context.ports[key].connected), keep: context.keep, fault: context.error }), { output: "numbers" }),
      ui.number("from"), ui.number("to"),
      ui.number("count", { max: limit }),
    ];
  },
});
