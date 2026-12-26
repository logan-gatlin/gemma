import { boolean, choice, gp, input, instruments, node, number, output, ui, type Paint, type Shadow, setting } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";

const passing = { "<": "<", "≤": "<=", "≥": "=>", ">": ">" }, tests = keysOf(passing);
type Test = keyof typeof passing;
const width = 212, height = 98, x = 84, y = 88.5, stop = 0.98, split = 0.1575;
const panes: readonly (readonly [sign: string, from: number, to: number])[] = [["<", -stop, -split], ["=", -split, split], [">", split, stop]];
const at = (angle: number, r: number) => gp.point([x + r * Math.sin(angle), y - r * Math.cos(angle)]);
const pane = (from: number, to: number) => `M${at(from, 77)}A77 77 0 0 1 ${at(to, 77)}L${at(to, 58)}A58 58 0 0 0 ${at(from, 58)}Z`;

const meter = (a: number | null, b: number | null, result: boolean | null, op: Test) => instruments.face(width, height, p => {
  const { draw, line, path, text } = p, { linear } = gp, lit = (sign: string) => passing[op].includes(sign);
  const bezel = (inset: number, fill: Paint, shadow?: Shadow) => draw.rect(inset, inset, 168 - 2 * inset, 96.4 - 2 * inset,
    { radius: 8 - inset, fill, ...(shadow ? { shadow } : {}) });
  bezel(0, "#0a0d0e", p.cast(1.2));
  bezel(1, linear("#5a6468", "#161c1e"));
  draw.rect(6, 6, 156, 84.4, { radius: 4, fill: "#0a0d0e" });
  draw.rect(7, 7, 154, 71, { radius: 3, fill: linear("#ece7d2", "#fbf8ea") });
  for (const [sign, from, to] of panes) draw.path(pane(from, to), { fill: lit(sign) ? "#f7b45c" : "#8b9390" });
  path(pane(-stop, stop), "#20282b", 2.4);
  for (const angle of [-split, split]) draw.path(`M${at(angle, 58)}L${at(angle, 77)}`, { stroke: "#20282b", strokeWidth: 2.4 });
  for (const [sign, from, to] of panes) {
    const middle = (from + to) / 2;
    text(sign, x + 67.5 * Math.sin(middle), y - 67.5 * Math.cos(middle) + 5.5, lit(sign) ? "#3b2405" : "#3d4543", 16);
  }
  let minor = "", major = "";
  for (let i = -10; i <= 10; i++) {
    const angle = stop * i / 10, mark = `M${at(angle, i % 5 ? 51 : 48)}L${at(angle, 54.5)}`;
    if (i % 5) minor += mark;
    else major += mark;
  }
  path(minor, "#57564b", 0.8);
  path(major, instruments.ink, 1.5);
  let angle = -1.16;
  if (a !== null && b !== null) {
    const range = Math.max(1, Math.abs(a), Math.abs(b)), delta = a / range - b / range;
    angle = Math.sign(delta) * (0.33 + 0.5 * Math.min(1, Math.abs(delta)));
  }
  angle = instruments.travel("needle", angle, 300, a !== null && b !== null);
  const needle = (drop: number, color: string) => line(x + 14 * Math.sin(angle), y - 14 * Math.cos(angle) + drop,
    x + 57 * Math.sin(angle), y - 57 * Math.cos(angle) + drop, color, 2.6);
  needle(2.6, "#0b101338");
  needle(0, "#d3260f");
  draw.rect(7, 7, 154, 9, { radius: 3, fill: linear("#060b0db0", "#060b0d00") });
  const edge = "M7 75a3 3 0 0 0 3 3H60Q66 78 68 74Q72 66 84 66T100 74Q102 78 108 78H158a3 3 0 0 0 3-3";
  draw.path(edge + "V86.4a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3Z", { fill: "#1b2224" });
  draw.path(edge, { stroke: "#7f8c90", strokeWidth: 1 });
  p.screw(x, 83.5, 4.8);
  p.lamp(result, 191, 49, 11);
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
  execute({ inputs: { a, b }, config: { op } }) {
    if (a === null || b === null) return null;
    return { result: [a < b, a <= b, a >= b, a > b][tests.indexOf(op)] };
  },
  display(context) {
    const { op } = context.config, { a, b } = instruments.samples(context, ["a", "b"]);
    return [
      instruments.mount(ui.fixed(width, height, meter(a, b, context.outputs.result, op)), { a: 49 }, { result: 49 }),
      ui.select("op"),
      ui.number("b"),
    ];
  },
});
