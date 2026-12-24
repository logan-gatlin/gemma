import { choice, input, instruments, number, ui } from "@gemma/core";

const functions = {
  sin: { of: sin => sin, color: "#63dfcd" },
  cos: { of: (sin, cos) => cos, color: "#78baff", ahead: true },
  tan: { of: (sin, cos) => sin / cos, color: "#ffbe72", gate: 1 },
  cot: { of: (sin, cos) => cos / sin, color: "#ff948c", gate: -1, ahead: true },
  sec: { of: (sin, cos) => 1 / cos, color: "#b49aff", gate: 0, ahead: true },
  csc: { of: sin => 1 / sin, color: "#7adb98", gate: 0 },
};
const names = Object.keys(functions), units = ["Radians", "Degrees"];

function sample(name, value, unit) {
  const evaluate = functions[name].of, degrees = unit === "Degrees";
  const angle = degrees ? value % 360 : value;
  const quarter = degrees ? 90 : Math.PI / 2;
  const n = Math.round(angle / quarter);
  let result;
  if (Number.isSafeInteger(n) && angle === n * quarter) {
    const i = ((n % 4) + 4) % 4;
    result = evaluate([0, 1, 0, -1][i], [1, 0, -1, 0][i]);
  } else {
    const radians = degrees ? angle * (Math.PI / 180) : angle;
    result = evaluate(Math.sin(radians), Math.cos(radians));
  }
  return Number.isFinite(result) ? result : null;
}

export default {
  name: "Trig",
  description: "Sine, cosine, tangent and their reciprocals",
  tags: ["trigonometry", "sin", "cos", "tan", "csc", "sec", "cot", "sine", "cosine", "tangent",
    "cosecant", "secant", "cotangent", "angle", "radians", "degrees", "function"],
  accent: "#63dfcd",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6"
    stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 9L1.5 7.9L2 6.9L2.5 5.9L3 5L3.5 4.3L4 3.8L4.5 3.5L5 3.4L5.5 3.5L6 3.8L6.5 4.3L7 5L7.5 5.9L8 6.9L8.5 7.9L9 9L9.5 10.1L10 11.1L10.5 12.1L11 13L11.5 13.7L12 14.2L12.5 14.5L13 14.6L13.5 14.5L14 14.2L14.5 13.7L15 13L15.5 12.1L16 11.1L16.5 10.1L17 9"/>
  </svg>`,
  inputs: { value: number(), function: input(choice(...names), "sin"), unit: input(choice(...units), "Radians") },
  outputs: { value: number() },
  labels: { inputs: { value: "Angle", unit: "Angle unit" }, outputs: { value: "Result" } },
  execute({ inputs: { value, function: name, unit } }) {
    if (value === null || name === null || unit === null) return null;
    return { value: sample(name, value, unit) };
  },
  display(context) {
    const name = instruments.sample(context, "function"), unit = instruments.sample(context, "unit");
    const degrees = unit === "Degrees";
    const turn = degrees ? 360 : 2 * Math.PI;
    const labels = degrees ? ["0", "90", "180", "270"] : ["0", "π/2", "π", "3π/2"];
    const value = context.ports.value.value;
    const phase = value == null || unit == null ? null : ((value % turn) / turn + 1) % 1;
    const { color, ...linkage } = functions[name] ?? {};
    const recorder = instruments.recorder(name == null ? null : t => sample(name, t * turn, unit), {
      labels, color, linkage, phase, value: context.output("value"),
    });
    return [
      ui.ports(recorder, { input: "value", output: "value" }),
      instruments.bank("function", names),
      instruments.bank("unit", units),
    ];
  },
};
