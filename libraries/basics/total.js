import { array, boolean, choice, input, instruments, itemOf, lengthOf, literal, number, output, sound, string, struct, texture, ui, union, vector, withGaps } from "@gemma/core";
import { example } from "./lists.js";

const numeric = [number(), vector(2), vector(3), vector(4)];
const countable = [string(), boolean(), texture(), sound(), struct({})];

const ways = {
  Sum: (a, b) => a + b,
  Mean: (a, b) => a + b,
  Min: Math.min,
  Max: Math.max,
  Count: null,
};
const measured = value => typeof value === "number" || Array.isArray(value);
const each = (a, b, of) => typeof a === "number" ? of(a, b) : a.map((n, i) => of(n, b[i]));
const finite = value => [value].flat().every(Number.isFinite);

function add(list, way, none) {
  const soFar = new Array(list.length), of = ways[way];
  let held = null, count = 0, last = way === "Count" ? 0 : way === "Sum" ? none : null;
  for (let i = 0; i < list.length; i++) {
    const value = list[i];
    if (value === null) {
      soFar[i] = null;
      continue;
    }
    count++;
    if (of) {
      if (!measured(value)) throw `${way} needs numbers`;
      if (held !== null && held.length !== value.length) throw "The items have different sizes";
      held = held === null ? value : each(held, value, of);
    }
    soFar[i] = last = !of ? count : way === "Mean" ? each(held, held, n => n / count) : held;
  }
  return { value: last, soFar };
}

const width = 236, height = 104, edge = 9, base = height - 12, tones = ["#ff8f7d", "#7de39a", "#7db8ff", "#d9b3ff"];

function graph(list, soFar, way, { preview, fault }) {
  const { mint } = instruments, count = list?.length;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault);
    if (!count || !soFar) return p.note("—");
    const columns = Math.min(109, count), step = (width - 2 * edge) / columns, gap = Math.min(1.5, 0.25 * step);
    const parts = Array.isArray(soFar.find(value => value !== null)) ? soFar.find(value => value !== null).length : 0;
    const of = (value, part) => value === null ? null : parts ? value[part] : value;
    const stacked = way === "Sum" || way === "Count", dense = stacked && count > 48, tracks = Array.from({ length: parts || 1 }, (_, i) => i);
    let least = 0, most = 0;
    for (const value of stacked ? soFar : list) if (value !== null) for (const part of tracks) {
      const n = parts ? value[part] : value;
      least = Math.min(least, n);
      most = Math.max(most, n);
    }
    const y = n => Math.round(100 * (base - (base - 14) * (most === least ? 0 : (n / 2 - least / 2) / (most / 2 - least / 2)))) / 100;
    const wide = Math.round(100 * (step - gap)) / 100;
    if (least < 0) p.line(edge, y(0), width - edge, y(0), instruments.grid, 1);
    for (const part of tracks) {
      let bars = "", trace = "", pen = "M", before = 0;
      for (let k = 0; k < columns; k++) {
        const i = Math.floor((k + 1) * count / columns) - 1, value = of(list[i], part), now = of(soFar[i], part), x = Math.round(100 * (edge + k * step)) / 100;
        if (now === null) {
          pen = "M";
          continue;
        }
        const [a, b] = dense ? [y(0), y(now)] : stacked ? [y(before), y(now)] : [y(0), y(value)], top = Math.min(a, b);
        bars += `M${x} ${top}h${wide}v${Math.max(1, Math.abs(a - b)).toFixed(2)}h-${wide}Z`;
        trace += `${pen === "M" ? `M${x} ${y(now)}` : `H${x}V${y(now)}`}h${wide}`;
        [pen, before] = ["", now];
      }
      if (bars && !parts) p.draw.path(bars, { fill: dense ? "#5fae9c60" : stacked ? "#5fae9c" : "#58777b" });
      if (trace) p.path(trace, parts ? tones[part] : "#e8f4ee", parts ? 2 : 1.6);
      const end = of(soFar.findLast(value => value !== null) ?? null, part);
      if (end === null) continue;
      const level = instruments.travel(`level:${part}`, y(end), 300, way);
      p.line(edge, level, width - 2, level, (parts ? tones[part] : mint) + "90", 1.2);
    }
    if (preview) p.veil();
  });
}

export default {
  name: "Total", accent: "#8fc7ff",
  description: "Make one number from a list of numbers",
  tags: ["sum", "mean", "average", "min", "minimum", "max", "add", "least", "smallest", "greatest", "largest", "count", "how many items", "length", "size",
    "running total", "cumulative", "reduce", "maximum", "center", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M13.8 5V3H4.2l5 6-5 6h9.6v-2"/>
  </svg>`,
  config: { way: "Sum" },
  validate: { way: choice(...Object.keys(ways)) },
  inputs: { list: input(array(union(...numeric, ...countable, literal(null))), null, "The numbers to combine, or any items to count.") },
  outputs({ shapes: { list }, config, connected }) {
    const item = connected.includes("list") && config.way !== "Count" ? itemOf(list) : number();
    const value = (item.union ?? [item]).every(shape => shape === "number" || shape.items === "number") ? item : number();
    return {
      value: output(value, "The result for the whole list."),
      soFar: output(array(value, lengthOf(list)), "The result up to each item, as a list."),
    };
  },
  labels: ({ config }) => ({ outputs: { value: config.way } }),
  execute({ inputs: { list }, config: { way }, shapes }) {
    if (!list) return null;
    const item = itemOf(shapes.list), { value, soFar } = add(list, way, item.items ? Array(item.length).fill(0) : 0);
    if (value !== null && !finite(value)) throw "The result is too large";
    return { value, soFar: withGaps(soFar) };
  },
  display(context) {
    const { way } = context.config, preview = !context.ports.list.connected, list = preview ? example : context.ports.list.value;
    const { value, soFar } = preview ? add(example, way) : { value: context.outputs.value, soFar: context.outputs.soFar };
    const result = instruments.screen(44, p => {
      if (Array.isArray(value)) value.forEach((n, i, peers) => p.number(n, { x: 10 + i * (width - 14) / value.length, y: 22, width: (width - 14) / value.length - 6, size: 15, digits: 5, peers, color: tones[i] }));
      else p.number(value, { x: 12, y: 22, width: width - 24, size: 24, digits: 10, color: preview ? instruments.dim : undefined });
    }, width);
    return [
      ui.column([
        instruments.mount(ui.fixed(width, height, graph(list, soFar, way, { preview, fault: context.error })), { list: height / 2 }, { soFar: height / 2 }),
        ui.ports(result, { output: "value" }),
      ], { gap: "joined" }),
      ui.select("way", { options: Object.keys(ways) }),
    ];
  },
};
