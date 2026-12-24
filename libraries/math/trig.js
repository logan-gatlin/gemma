import { choice, input, instruments, number, ui } from "@gemma/core";

const functions = {
  sin: { of: sin => sin, color: "#63dfcd" },
  cos: { of: (sin, cos) => cos, color: "#78baff", ahead: true },
  tan: { of: (sin, cos) => sin / cos, color: "#ffbe72", gate: true },
};
const names = Object.keys(functions);

function sample(name, degrees) {
  const angle = degrees % 360, quarter = angle / 90, i = (quarter + 4) % 4, radians = angle * Math.PI / 180;
  const [sin, cos] = Number.isInteger(quarter) ? [[0, 1, 0, -1][i], [1, 0, -1, 0][i]] : [Math.sin(radians), Math.cos(radians)];
  const result = functions[name].of(sin, cos);
  return Number.isFinite(result) ? result : null;
}

export default {
  name: "Trig",
  description: "Sine, cosine or tangent of an angle in degrees",
  tags: ["trigonometry", "sin", "cos", "tan", "sine", "cosine", "tangent", "angle", "degrees", "wave"],
  accent: "#63dfcd",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6"
    stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 9L1.5 7.9L2 6.9L2.5 5.9L3 5L3.5 4.3L4 3.8L4.5 3.5L5 3.4L5.5 3.5L6 3.8L6.5 4.3L7 5L7.5 5.9L8 6.9L8.5 7.9L9 9L9.5 10.1L10 11.1L10.5 12.1L11 13L11.5 13.7L12 14.2L12.5 14.5L13 14.6L13.5 14.5L14 14.2L14.5 13.7L15 13L15.5 12.1L16 11.1L16.5 10.1L17 9"/>
  </svg>`,
  inputs: { value: number(), function: input(choice(...names), "sin") },
  outputs: { value: number() },
  labels: { inputs: { value: "Angle" }, outputs: { value: "Result" } },
  execute: ({ inputs: { value, function: name } }) =>
    value === null || name === null ? null : { value: sample(name, value) },
  display(context) {
    const name = instruments.sample(context, "function"), { value } = context.ports.value, { color, ...linkage } = functions[name] ?? {};
    const recorder = instruments.recorder(name && (t => sample(name, t * 360)), {
      labels: ["0", "90", "180", "270"], color, linkage, phase: value === null ? null : (value / 360 % 1 + 1) % 1, value: context.output("value"),
    });
    return [ui.ports(recorder, { input: "value", output: "value" }), instruments.bank("function", names)];
  },
};
