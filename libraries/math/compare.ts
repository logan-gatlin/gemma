import { boolean, choice, gp, input, number, output, setting } from "@gemma/core";
import { keysOf, node, series } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel } from "@gemma/ui";

const passing = { "<": "<", "≤": "<=", "≥": "=>", ">": ">" }, tests = keysOf(passing);
type Test = keyof typeof passing;
const width = 212, height = 98, x = 84, y = 88.5, stop = 0.98, split = 0.1575;
const panes: readonly (readonly [sign: string, from: number, to: number])[] = [["<", -stop, -split], ["=", -split, split], [">", split, stop]];
const at = (angle: number, r: number) => gp.point([x + r * Math.sin(angle), y - r * Math.cos(angle)]);
const pane = (from: number, to: number) => `M${at(from, 77)}A77 77 0 0 1 ${at(to, 77)}L${at(to, 58)}A58 58 0 0 0 ${at(from, 58)}Z`;

const meter = (a: number | null, b: number | null, result: boolean | null | undefined, op: Test) => canvas(width, height, p => {
  p.rect(0, 0, 168, height, { fill: "hole", radius: 7, lift: 1.2 });
  p.rect(6, 6, 156, 84, "paper");
  for (const [sign, from, to] of panes) {
    const middle = (from + to) / 2;
    p.path(pane(from, to), { fill: passing[op].includes(sign) ? "#f7b45c" : "#a3aeac", stroke: "bright", width: 2.4 });
    p.show(sign, x + 67.5 * Math.sin(middle), y - 67.5 * Math.cos(middle), undefined, undefined, { size: 16 });
  }
  let marks = "";
  for (let i = -10; i <= 10; i++) {
    const angle = stop * i / 10;
    marks += `M${at(angle, i % 5 ? 51 : 48)}L${at(angle, 54.5)}`;
  }
  p.path(marks, { stroke: "quiet", width: 1.2 });
  let reading = -1.16;
  if (a !== null && b !== null) {
    const range = Math.max(1, Math.abs(a), Math.abs(b)), delta = a / range - b / range;
    reading = Math.sign(delta) * (0.33 + 0.5 * Math.min(1, Math.abs(delta)));
  }
  const angle = travel("needle", reading);
  p.path(`M${at(angle, 2)}L${at(angle, 57)}`, { stroke: "#d3260f", width: 2.5, lift: 2 });
  p.path("M6 75Q6 78 9 78H60Q66 78 68 74Q72 66 84 66T100 74Q102 78 108 78H159Q162 78 162 75V92H6Z", "#1b2224");
  p.circle(x, 81, 5, "screw");
  p.circle(191, height / 2, 13, "glass");
  p.show(result, 178, height / 2 - 13, 26, 26);
});

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 13.5a7.2 7.2 0 0 1 14 0M4 16.2h10M9 13.5l3.4-6"/>
  </svg>`,
  accent: "#c5acff",
  name: "Compare", description: "Compare numbers or test a threshold",
  tags: ["condition", "less", "greater", "more", "larger", "bigger", "smaller", "above", "below"],
  settings: { op: setting(choice(...tests), ">") },
  inputs: {
    a: input(number(), null, "The number to test."),
    b: input(number(), 0, "The number to compare it with."),
  },
  outputs: { result: output(boolean(), "Whether the comparison is true.") },
  execute({ a, b, op }) {
    if (a === null || b === null) return null;
    return { result: [a < b, a <= b, a >= b, a > b][tests.indexOf(op)] };
  },
  whole({ op }) {
    const a = series("a"), b = series("b");
    if (a === undefined || b === undefined) return null;
    const count = typeof a === "number" ? (b as Float64Array).length : a.length, result = new Array<boolean | null>(count);
    for (let i = 0; i < count; i++) {
      const x = typeof a === "number" ? a : a[i], y = typeof b === "number" ? b : b[i];
      result[i] = x !== x || y !== y ? null : op === "<" ? x < y : op === "≤" ? x <= y : op === "≥" ? x >= y : x > y;
    }
    return { result };
  },
  display: ({ op, a, b }, { result }) => plate(
    meter(a, b, result, op).ports({ input: "a", output: "result" }),
    field("op", { label: "" }),
    field("b"),
  ),
});
