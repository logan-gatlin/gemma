import { type Table, all } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { recorder } from "./recorder.ts";

interface Ratio { readonly of: (sin: number, cos: number) => number; readonly color: string }
const functions = {
  Sin: { of: sin => sin, color: "#288275" },
  Cos: { of: (sin, cos) => cos, color: "#426b96" },
  Tan: { of: (sin, cos) => sin / cos, color: "#946331" },
} satisfies Table<Ratio>;

function sample(name: keyof typeof functions, degrees: number) {
  const angle = degrees % 360, quarter = angle / 90, i = (quarter + 4) % 4, radians = angle * Math.PI / 180;
  const right = Number.isInteger(quarter), sin = right ? [0, 1, 0, -1][i] : Math.sin(radians), cos = right ? [1, 0, -1, 0][i] : Math.cos(radians);
  const result = functions[name].of(sin, cos);
  return Number.isFinite(result) ? result : null;
}

type Row = {
  /** The angle, in degrees. */
  angle: number | null;
};

type Result = {
  /** The sine, cosine or tangent of the angle. */
  result: number | null;
};

export default class Trig {
  static meta = {
    name: "Trig",
    description: "Sine, cosine or tangent of an angle in degrees",
    tags: ["sin", "cos", "sine", "tan", "angle", "trigonometry", "cosine", "tangent", "degrees", "wave"],
    accent: "#63dfcd",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6"
      stroke-linecap="round" stroke-linejoin="round">
      <path d="M1 9L1.5 7.9L2 6.9L2.5 5.9L3 5L3.5 4.3L4 3.8L4.5 3.5L5 3.4L5.5 3.5L6 3.8L6.5 4.3L7 5L7.5 5.9L8 6.9L8.5 7.9L9 9L9.5 10.1L10 11.1L10.5 12.1L11 13L11.5 13.7L12 14.2L12.5 14.5L13 14.6L13.5 14.5L14 14.2L14.5 13.7L15 13L15.5 12.1L16 11.1L16.5 10.1L17 9"/>
    </svg>`,
  };
  op: "Sin" | "Cos" | "Tan" = "Sin";

  execute(given: readonly Row[]): Result[] {
    const { op } = this;
    return given.map(({ angle }) => {
      if (angle === null) return { result: null };
      const result = sample(op, angle);
      if (result === null) throw `${op} has no value at ${angle}°`;
      return { result };
    });
  }

  display({ angle }: Row) {
    const { outputs, index } = all<Trig>(), result = outputs[index]?.result;
    const { op } = this;
    return plate(
      recorder(op, angle, result, degrees => sample(op, degrees), functions[op].color).ports({ input: "angle", output: "result" }),
      field("op", { label: "" }),
    );
  }
}
