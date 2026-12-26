import { boolean, choice, gp, input, instruments, node, output, ui } from "@gemma/core";

const ops = ["AND", "OR", "XOR", "NOT"] as const;
const width = 212, height = 95, y = height / 2, top = 22, bottom = height - top;

type Signal = boolean | null;
interface Gate { readonly a: Signal; readonly b: Signal; readonly result: Signal; readonly op: typeof ops[number] }
const gate = ({ a, b, result, op }: Gate) => instruments.face(width, height, p => {
  const { draw, line, path } = p, { linear } = gp, { mint, low, tint } = instruments, on = result === true;
  const x = 141.5, r = 42, bend = x - 78, lens = r - 9, weight = 2.4;
  const unary = op === "NOT", curved = op === "OR" || op === "XOR", pins = unary ? [0] : [-7, 7];
  const lead = (d: string, value: Signal) => {
    path(d, "#2a3438", 6);
    if (value) path(d, mint + "40", 6);
    path(d, value ? mint : "#5a6a6e", weight);
  };
  for (const [i, center] of [top, bottom].entries()) {
    const active = i < pins.length, end = y + (pins[i] ?? 12);
    const d = `M0 ${center}H${bend}L${bend + Math.abs(end - center)} ${end}H${active ? x : x - r + 2}`;
    if (active) lead(d, i ? b : a);
    else path(d, "#a3adaf", weight);
    p.well(5, center - 11, 48, 22, 4);
    p.value(active ? i ? b : a : null, { x: 10, y: center, width: 37, size: 13 });
  }
  draw.circle(x, y, r, { fill: "#20272a", shadow: p.cast(1.8) });
  draw.circle(x, y, r - 0.7, { fill: linear("#fbfcf9", "#7c888c") });
  draw.circle(x, y, r - 6, { fill: linear("#4d585c", "#e4e9e8") });
  draw.circle(x, y, r - 7.4, { fill: "#07090a" });
  lead(`M${x + r - 2} ${y}H${width}`, on);
  draw.circle(x, y, lens, { fill: on ? linear(tint(mint, 0.6), mint) : linear("#1c2729", "#465757"),
    ...instruments.glow("gate", on, mint, 10, 0.69) });

  const color = on ? "#12493f" : result == null ? low : "#e4eeeb";
  const mark = (d: string) => path(`M${x} ${y}${d}`, color, 2.6);
  if (unary) {
    mark("m-13-14v28l22-14z");
    draw.circle(x + 13.5, y, 4.5, { stroke: color, strokeWidth: weight });
  } else if (op === "AND") mark("m-13-13h14a13 13 0 0 1 0 26h-14z");
  else if (curved) mark("m-13-13q21 0 29 13q-8 13-29 13q10-13 0-26z");
  if (op === "XOR") mark("m-18-13q10 13 0 26");
  for (const dy of pins) {
    const back = curved ? (op === "XOR" ? -18 : -13) + 5 * (1 - (dy / 13) ** 2) : -13;
    line(x - Math.sqrt(lens ** 2 - dy ** 2), y + dy, x + back, y + dy, color, weight);
  }
  line(x + (unary ? 18 : curved ? 16 : 14), y, x + lens, y, color, weight);
  if (result != null) draw.circle(x - 14, y - 21, 3, { fill: on ? "#ffffff" : "#ffffff50" });
  p.text(instruments.caption(result), x, y + 25.5, color, 11);
});

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 4.5h4v9h-4M5.5 9h3"/><circle cx="12.7" cy="9" r="4.2" fill="currentColor" stroke="none"/>
  </svg>`,
  accent: "#c5acff",
  name: "Logic", description: "Combine true and false signals, or invert one",
  tags: ["and", "boolean", "or", "xor", "not", "logic gate", "both", "all", "any", "conditions", "if"],
  inputs: {
    a: input(boolean(), null, "The first signal."),
    b: input(boolean(), null, "The second signal."),
  },
  config: { op: "AND" },
  validate: { op: choice(...ops) },
  when: { b: ({ config }) => config.op !== "NOT" },
  outputs: { result: output(boolean(), "Whether the rule holds for the signals.") },
  execute({ inputs: { a, b }, config: { op } }) {
    if (a === null || (op !== "NOT" && b === null)) return null;
    return { result: { AND: a && b, OR: a || b, XOR: a !== b, NOT: !a }[op] };
  },
  display(context) {
    const { ports: { a, b }, config: { op } } = context;
    const lamp = gate({ a: a.value, b: b.value, result: context.outputs.result, op });
    return [
      instruments.mount(ui.fixed(width, height, lamp), { a: top, b: bottom }, { result: y }),
      ui.select("op", { options: ops }),
    ];
  },
});
