import { choice, input, node, number, output, ui, type Table, setting } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { recorder, type Linkage } from "./recorder.ts";

interface Ratio extends Linkage { readonly of: (sin: number, cos: number) => number; readonly color: string }
const functions = {
  Sin: { of: sin => sin, color: "#63dfcd" },
  Cos: { of: (sin, cos) => cos, color: "#78baff", ahead: true },
  Tan: { of: (sin, cos) => sin / cos, color: "#ffbe72", gate: true },
} satisfies Table<Ratio>;
const names = keysOf(functions);

function sample(name: keyof typeof functions, degrees: number) {
  const angle = degrees % 360, quarter = angle / 90, i = (quarter + 4) % 4, radians = angle * Math.PI / 180;
  const right = Number.isInteger(quarter), sin = right ? [0, 1, 0, -1][i] : Math.sin(radians), cos = right ? [1, 0, -1, 0][i] : Math.cos(radians);
  const result = functions[name].of(sin, cos);
  return Number.isFinite(result) ? result : null;
}

export default node({
  name: "Trig",
  description: "Sine, cosine or tangent of an angle in degrees",
  tags: ["sin", "cos", "sine", "tan", "angle", "trigonometry", "cosine", "tangent", "degrees", "wave"],
  accent: "#63dfcd",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6"
    stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 9L1.5 7.9L2 6.9L2.5 5.9L3 5L3.5 4.3L4 3.8L4.5 3.5L5 3.4L5.5 3.5L6 3.8L6.5 4.3L7 5L7.5 5.9L8 6.9L8.5 7.9L9 9L9.5 10.1L10 11.1L10.5 12.1L11 13L11.5 13.7L12 14.2L12.5 14.5L13 14.6L13.5 14.5L14 14.2L14.5 13.7L15 13L15.5 12.1L16 11.1L16.5 10.1L17 9"/>
  </svg>`,
  settings: { op: setting(choice(...names), "Sin") },
  inputs: { angle: input(number(), null, "The angle, in degrees.") },
  outputs: { result: output(number(), "The sine, cosine or tangent of the angle.") },
  execute({ inputs: { angle }, config: { op } }) {
    if (angle === null) return null;
    const result = sample(op, angle);
    if (result === null) throw `${op} has no value at ${angle}°`;
    return { result };
  },
  display(context) {
    const { op } = context.config, { value: angle } = context.ports.angle, { color, ...linkage }: Ratio = functions[op];
    const strip = recorder(t => sample(op, t * 360), {
      color, linkage, phase: angle === null ? null : (angle / 360 % 1 + 1) % 1, value: context.outputs.result, fault: context.error,
    });
    return [strip, ui.select("op")];
  },
});
