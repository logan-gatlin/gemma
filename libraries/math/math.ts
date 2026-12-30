import { all, warn, type Table } from "@gemma/core";
import type { Channels } from "@gemma/core/blocks.ts";
import { plugged, withFallback } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";
import { isSound, mix, type Either } from "./sounds.ts";

interface Operation { readonly print: string; readonly sign?: string; readonly of: (a: number, b: number) => number; readonly fault?: (a: number, b: number) => string | false }
function modulo(a: number, b: number) {
  const rest = a % b, n = rest && rest < 0 !== b < 0 ? rest + b : rest;
  return n === b ? 0 : n;
}

const pairs = {
  Add: { print: "+", of: (a, b) => a + b },
  Subtract: { print: "−", of: (a, b) => a - b },
  Multiply: { print: "×", of: (a, b) => a * b },
  Divide: { print: "÷", of: (a, b) => a / b, fault: (a, b) => b === 0 && "B must not be 0" },
  Mod: { print: "Mod", of: modulo, fault: (a, b) => b === 0 && "B must not be 0" },
  Power: {
    print: "Aᴮ", sign: "^", of: (a, b) => a ** b,
    fault: (a, b) => a === 0 && b < 0 ? "A must not be 0" : a < 0 && !Number.isInteger(b) && "B must be whole",
  },
  Min: { print: "Min", of: Math.min },
  Max: { print: "Max", of: Math.max },
} satisfies Table<Operation>;
const singles = {
  Negate: { print: "−A", sign: "−", of: a => -a },
  Abs: { print: "Abs", of: Math.abs },
  Floor: { print: "Floor", of: Math.floor },
  Ceil: { print: "Ceil", of: Math.ceil },
  Round: { print: "Round", of: Math.round },
  Root: { print: "√A", sign: "√", of: Math.sqrt, fault: a => a < 0 && "A must be 0 or more" },
  Exp: { print: "eᴬ", sign: "e^", of: Math.exp },
  Ln: { print: "Ln", of: Math.log, fault: a => a <= 0 && "A must be above 0" },
  Hertz: { print: "♪→Hz", sign: "♪", of: note => 440 * 2 ** ((note - 69) / 12) },
} satisfies Table<Operation>;
const operations = { ...pairs, ...singles };
type Op = keyof typeof operations;
const unary = (op: Op) => Object.hasOwn(singles, op);

const sounding: Partial<Record<Op, (a: Either, b: Either, previous?: Channels) => ReturnType<typeof mix>>> = {
  Add: (a, b, last) => mix(last, [["A", a, 1], ["B", b, 1]]),
  Subtract: (a, b, last) => mix(last, [["A", a, 1], ["B", b, -1]]),
  Multiply(a, b, last) {
    if (!isSound(b)) return mix(last, [["A", a, b]]);
    if (!isSound(a)) return mix(last, [["B", b, a]]);
    return mix(last, [["A", a, 1], ["B", b, 1]], true);
  },
  Divide(a, b, last) {
    if (isSound(b)) throw "B must be a number";
    return mix(last, [["A", a, 1 / b]]);
  },
  Negate: (a, _, last) => mix(last, [["A", a, -1]]),
};

const plain = (value: Either) => isSound(value) ? NaN : value;

const defaultNote = () => plugged("a") ? null : 69;

function calculate(op: Op, a: Either | null, second: Either | null, previous?: Channels) {
  const alone = unary(op), b = alone ? 0 : second;
  if (a === null || b === null) return { result: null };
  const { of, fault }: Operation = operations[op], heard = isSound(a) || isSound(b), play = sounding[op];
  if (heard && !play) throw `${op} needs ${alone ? "a number" : "numbers"}`;
  const reason = fault?.(plain(a), plain(b));
  if (reason) throw reason;
  if (heard && play) return play(a, b, previous);
  const value = of(plain(a), plain(b));
  if (!Number.isFinite(value)) throw "The result is too large";
  return { result: value === 0 ? 0 : value };
}

const width = 212, height = 133, first = 19, second = 66, rule = 83;

const keypad = (now: Op) => canvas(width, 161, p => {
  for (const [title, group, left] of [["A and B", pairs, 0], ["A only", singles, 108]] as const) {
    p.show(title, left, 0, 104, 18, { size: 13, color: "quiet" });
    Object.entries<Operation>(group).forEach(([op, { print }], i) => p.show(print, left + i % 2 * 53, 22 + (i >> 1) * 28, 51, 26, { size: 13, fill: op === now ? "down" : "key", onPress: { op } }));
  }
});

type Row<T> = {
  /** The first number or sound, or for Hertz a note where 60 is middle C. */
  a: T | null;
  /** The second number or sound; without it, A goes through unchanged. */
  b?: T | null;
};

type Result<T> = {
  /** What comes out of the calculation. */
  result: T | null;
};

export default class Arithmetic<T extends Either> {
  static meta = {
    name: "Math", accent: "#61e3c2",
    description: "Arithmetic, powers and rounding on one or two numbers. Also mixes sounds, makes them louder and turns notes into hertz",
    tags: ["add", "+", "-", "*", "×", "sum", "÷", "%", "^", "plus", "subtract", "minus", "difference", "multiply", "times", "product", "maximum",
      "minimum", "/", "divide", "quotient", "ratio", "modulo", "modulus", "remainder", "wrap", "cycle", "power", "exponent", "negate", "invert",
      "absolute", "floor", "ceiling", "round", "square root", "exponential", "logarithm", "sound", "mix", "volume", "gain", "louder", "quieter",
      "fade", "note", "midi", "pitch", "frequency", "hertz", "hz", "integer", "whole number", "sqrt", "root", "formula", "expression", "calculate"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M5 2.2v5.6M2.2 5h5.6M10.6 5h5.2M3 11l4 4M7 11l-4 4M10.6 13h5.2M13.2 10.2v.1M13.2 15.7v.1"/>
    </svg>`,
  };
  op: Op = "Add";
  a: number | null = null;
  b?: number;
  private channels?: (Channels | undefined)[];

  execute(given: readonly Row<T>[]): Result<T>[] {
    const { op } = this, alone = unary(op), fallback = op === "Hertz" ? defaultNote() : null;
    let channels: Arithmetic<T>["channels"];
    const operation: Operation = operations[op];
    const results = given.map((row, i) => {
      const a = row.a ?? fallback, b = alone ? undefined : row.b;
      if (typeof a === "number" && typeof b === "number" && !operation.fault) {
        const result = operation.of(a, b);
        if (!Number.isFinite(result)) throw "The result is too large";
        return { result: result === 0 ? 0 : result };
      }
      if (b === undefined && !alone) return { result: a };
      const answer = calculate(op, a, b ?? null, this.channels?.[i]);
      if ("channels" in answer) {
        (channels ??= [])[i] = answer.channels;
        if (answer.error) warn(answer.error);
      }
      return { result: answer.result };
    });
    this.channels = channels;
    return results as Result<T>[];
  }

  display({ a, b }: Row<T>) {
    const { op } = this, { outputs, index } = all<Arithmetic<T>>(), result = outputs[index]?.result;
    const { print, sign = print }: Operation = operations[op], alone = unary(op);
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.path([[12, rule], [width - 12, rule]], { stroke: "faint", width: 1.4 });
      const [x, , span] = p.show(sign, 12, (alone ? first : second) - 16, 58, 32, { color: "hand", size: sign.length > 1 ? 15 : 20, align: "start" }).box;
      const left = alone && isSound(a) ? x + span : 58;
      if (op === "Hertz") p.show(a, 54, first - 14, 154, 28, withFallback(defaultNote(), { type: "a", step: 1, size: 18 }));
      else p.show(a, left, first - 14, width - left - 12, 28, { size: 18, align: "end" });
      if (!alone && isSound(b)) p.show(b, 58, second - 14, width - 70, 28);
      else if (!alone) p.show(b, 54, second - 14, 154, 28, { type: "b", size: 18 });
      const shut = travel("shutter", alone ? 32 : 0);
      if (shut > 0.5) p.rect(3, second - 16, width - 6, shut, "hole", () => {
        for (let y = 0; y < shut; y += 8) p.rect(3, second - 16 + y, width - 6, 7.2, ["#f2f5f3", "#97a3a7"]);
      });
      p.show(result, 12, rule, width - 24, height - rule, { size: 28, align: "end" });
    }).ports({ input: "a", at: first / height });
    face.ports({ input: "b", at: second / height });
    if (alone) face.hide("b");
    return plate(face.ports({ output: "result", at: 108 / height }), keypad(op));
  }
}
