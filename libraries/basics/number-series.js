import { array, gp, input, instruments, number, ui } from "@gemma/core";

const width = 236, height = 96, edge = 16, room = width - 2 * edge, row = 46, rule = 60, size = 24, limit = 1_000_000;
const ends = ["from", "to"];
const whole = count => Math.max(0, Math.floor(count));

function spread(from, to, count) {
  const n = whole(count), last = n - 1;
  return Array.from({ length: n }, (_, i) => i && i === last ? to : from + (i && (to - from) * (i / last)));
}

function scaleOf(from, to) {
  const span = Math.abs(to - from) || Math.abs(from) || 1, step = gp.roundUp(span / 8);
  const least = Math.floor(Math.min(from, to) / step) - 1, most = Math.ceil(Math.max(from, to) / step) + 1;
  return { step, least, most, ends: [least * step, most * step] };
}

function ruler(from, to, count, locked, hold) {
  const { mint, amber, ivory, dim, paper, measure, formatNumber, travel } = instruments;
  const ready = [from, to, count].every(Number.isFinite) && Number.isFinite(to - from);
  const scale = ready && hold(scaleOf(from, to), ({ ends: [low, high] }) => [from, to].every(n => n >= low && n <= high));
  const [low, high] = ready ? scale.ends.map((n, i) => travel("end" + i, n)) : [], at = n => edge + room * (n - low) / (high - low);
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.draw.rect(4, rule, width - 8, height - rule - 4, { radius: 2, fill: paper });
    if (!ready) return p.note("—", { y: row - 12 });
    const { step, least, most } = scale, mark = "#47463c", within = (x, reach) => x > reach && x < width - reach;
    let ticks = "";
    for (let i = 5 * least; i <= 5 * most; i++) {
      const x = gp.round(at(i * step / 5));
      if (within(x, 6)) ticks += `M${x} ${rule}v${i % 5 ? 6 : 12}`;
    }
    p.path(ticks, mark, 1);
    const write = n => formatNumber("default", n, { digits: 4 }).text, wide = text => 12 * measure(text);
    const numbers = Array.from({ length: most - least + 1 }, (_, i) => write((least + i) * step));
    const every = Math.ceil((Math.max(...numbers.map(wide)) + 6) * (most - least) / room);
    numbers.forEach((text, i) => {
      const x = at((least + i) * step);
      if (i % every === 0 && within(x, wide(text) / 2 + 5)) p.text(x, height - 11, text, mark, 12);
    });
    const n = whole(count), [first, last] = [from, to].map(at);
    p.line(first, row, last, row, dim, 2);
    const shown = Math.min(n, 60), dots = spread(from, to, shown), texts = dots.map(write), pitch = Math.abs(last - first) / Math.max(1, n - 1);
    const roomy = n === shown && Math.max(...texts.map(wide)) + 8 < pitch;
    dots.forEach((value, i) => {
      const x = at(value), side = wide(texts[i]) / 2 + 8;
      p.line(x, row, x, rule - 1, mint + "70", 1);
      p.draw.circle(x, row, 3, { fill: mint });
      if (roomy || !i || i === shown - 1 && Math.abs(last - first) > 2 * side) p.text(Math.max(side, Math.min(width - side, x)), 26, texts[i], mint, 12);
    });
    [first, last].forEach((x, i) => {
      p.draw.circle(x, row, 6.5, { fill: "#0b1013" });
      p.draw.circle(x, row, 5, { fill: locked[i] ? ivory : amber });
      if (!locked[i]) p.ways([x, row], 6.5, amber);
    });
  });
  const board = gp.div().sizeFull().relative().child(face);
  if (ready) [from, to].forEach((value, i) => {
    if (!locked[i]) board.child(gp.div().absolute().left(at(value) - size / 2).top(row - size / 2).size(size).rounded(size / 2)
      .cursor("ew-resize").hover({ bg: "#ffc06b45" }).onDrag(ui.action("pull", ends[i])));
  });
  return ui.fixed(width, height, board);
}

export default {
  name: "Number Series", accent: "#8fc7ff",
  description: "Evenly spaced numbers from one end to the other, both ends included",
  tags: ["linspace", "sequence", "steps", "count up", "counting", "index", "indices", "arange", "for loop", "1 2 3", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2.5 13.5h13M2.5 13.5v-3M6.8 13.5v-5M11.2 13.5v-7M15.5 13.5v-9"/>
  </svg>`,
  inputs: {
    from: input(number(), 0, "The first number."),
    to: input(number(), 10, "The last number."),
    count: input(number(), 5, "How many numbers there are, with both ends."),
  },
  outputs: ({ config, connected }) => ({
    numbers: [array(number(), connected.includes("count") ? "*" : whole(config.count)), "The numbers in order, evenly spaced."],
  }),
  execute({ inputs: { from, to, count } }) {
    if ([from, to, count].includes(null)) return null;
    if (count > limit) throw `This makes at most ${limit.toLocaleString("en")} numbers`;
    if (!Number.isFinite(to - from)) throw "Too large";
    return { numbers: spread(from, to, count) };
  },
  actions: {
    pull({ start, inputs, connected, dx, moved, data: name }) {
      const [from, to] = ends.map(key => connected.includes(key) ? inputs[key] : start[key]);
      const [low, high] = scaleOf(from, to).ends;
      return { [name]: moved(start[name], dx, (high - low) / room) };
    },
  },
  display(context) {
    const [from, to, count] = [...ends, "count"].map(key => instruments.sample(context, key));
    return [
      ui.ports(ruler(from, to, count, ends.map(key => context.ports[key].connected), context.hold), { output: "numbers" }),
      ui.number("from"), ui.number("to"),
      ui.number("count", { format: "integer", min: 0, max: limit, step: 1 }),
    ];
  },
};
