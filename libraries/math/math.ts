import { choice, createSound, gp, input, instruments, keysOf, literal, node, output, ui, union, type Off, type Sound, type Table, type Tools } from "@gemma/core";
import { either, isSound, kindOf, mix, type Either } from "./sounds.ts";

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
const operations = { ...pairs, ...singles }, names = keysOf(operations);
type Op = keyof typeof operations;
const unary = (op: Op) => Object.hasOwn(singles, op);

const louder = (a: Either, level: number) => mix(["A", a, level]);
const sounding: { readonly [K in Op]?: (a: Either, b: Either) => Sound } = {
  Add: (a, b) => mix(["A", a, 1], ["B", b, 1]),
  Subtract: (a, b) => mix(["A", a, 1], ["B", b, -1]),
  Multiply: (a, b) => !isSound(b) ? louder(a, b) : isSound(a) ? createSound("product", { from: [a, b] }) : louder(b, a),
  Divide(a, b) {
    if (isSound(b)) throw "B must be a number";
    return louder(a, 1 / b);
  },
  Negate: a => louder(a, -1),
};

const plain = (value: Either) => isSound(value) ? NaN : value;

function calculate(op: Op, a: Either | null, second: Either | null) {
  const alone = unary(op), b = alone ? 0 : second;
  if (a === null || b === null) return null;
  const { of, fault }: Operation = operations[op], heard = isSound(a) || isSound(b), play = sounding[op];
  if (heard && !play) throw `${op} needs ${alone ? "a number" : "numbers"}`;
  const reason = fault?.(plain(a), plain(b));
  if (reason) throw reason;
  if (heard && play) return play(a, b);
  const value = of(plain(a), plain(b));
  if (!Number.isFinite(value)) throw "The result is too large";
  return value === 0 ? 0 : value;
}

const width = 212, height = 133, right = width - 12, first = 19, second = first + instruments.jack, rule = 83, total = 108;

function shutter({ draw, cast }: Tools, y: number, height: number) {
  const { linear } = gp, x = 3, span = width - 6, slat = 8, shade = 6;
  draw.rect(x, y, span, height, { fill: "#39454a", shadow: cast(1.4) });
  for (let at = y; at < y + height - 0.8; at += slat)
    draw.rect(x, at, span, Math.min(slat, y + height - at) - 0.8, { fill: linear("#f2f5f3", "#97a3a7") });
  draw.rect(x, y, shade, height, { fill: linear("#060b0dc0", "#060b0d00", 90) });
  draw.rect(x + span - shade, y, shade, height, { fill: linear("#060b0d00", "#060b0dc0", 90) });
}

type Wave = (at: number) => number;
interface Register {
  readonly a: Either | null; readonly b: Either | null; readonly sign: string; readonly alone: boolean; readonly typed: boolean; readonly result: Wave | number | null; readonly fault: string | Off;
}
function register({ a, b, sign, alone, typed, result, fault }: Register) {
  const { amber, mint, red, dim, ripple } = instruments;
  const glass = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.line(12, rule, right, rule, dim, 1.4);
    const figure = { x: 58, width: right - 58, size: 18, digits: 10, color: mint };
    const from = sign.length > 1 ? 72 : 40, wave = (of: Wave, y: number, height: number, weight?: number) => p.wave(of, from, y, right - from, height, mint, weight);
    const show = (value: Either | null, y: number) => isSound(value) ? wave(ripple(value), y, 25) : p.number(value, { ...figure, y });
    show(a, first);
    if (!alone && !typed) show(b, second);
    const caret = sign === "^";
    p.text(sign, 12, (alone ? first : second) + (caret ? 11 : 6), amber, caret ? 25 : sign.length > 1 ? 15 : 20, "start");
    if (fault) p.text(fault, right, total + 5, red, 14, "end", right - 12);
    else if (typeof result === "function") wave(result, total, 38, 2);
    else p.number(result, { x: 12, width: right - 12, y: total, size: 28, digits: 10, color: mint });
    const shut = instruments.travel("shutter", alone ? 32 : 0);
    if (shut > 0.5) shutter(p, second - 16, shut);
  });
  const face = gp.div().sizeFull().relative().child(glass.absolute().inset(0));
  if (typed && !alone && !isSound(b)) face.child(instruments.inlay("b", b, { width: 154, height: 28, size: 18 }).absolute().left(54).top(second - 14));
  return ui.fixed(width, height, face);
}

export default node({
  name: "Math", accent: "#61e3c2",
  description: "Arithmetic, powers and rounding on one or two numbers. Also mixes sounds, makes them louder and turns notes into hertz",
  tags: ["add", "+", "-", "*", "×", "sum", "÷", "%", "^", "plus", "subtract", "minus", "difference", "multiply", "times", "product", "maximum",
    "minimum", "/", "divide", "quotient", "ratio", "modulo", "modulus", "remainder", "wrap", "cycle", "power", "exponent", "negate", "invert",
    "absolute", "floor", "ceiling", "round", "square root", "exponential", "logarithm", "sound", "mix", "volume", "gain", "louder", "quieter",
    "fade", "note", "midi", "pitch", "frequency", "hertz", "hz", "integer", "whole number", "sqrt", "root", "formula", "expression", "calculate"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M5 2.2v5.6M2.2 5h5.6M10.6 5h5.2M3 11l4 4M7 11l-4 4M10.6 13h5.2M13.2 10.2v.1M13.2 15.7v.1"/>
  </svg>`,
  inputs: {
    a: input(either, null, "The first number or sound."),
    b: input(union(either, literal(null)), null, "The second number or sound; without it, A goes through unchanged.", { role: "override" }),
  },
  config: { op: "Add" },
  validate: { op: choice(...names) },
  when: { b: ({ config }) => !unary(config.op) },
  outputs: facts => ({ result: output(kindOf(facts, ["a", "b"]), "What comes out of the calculation.") }),
  execute: ({ inputs: { a, b }, config: { op }, connected }) => ({ result: b !== null || unary(op) || connected.includes("b") ? calculate(op, a, b) : a }),
  display(context) {
    const { ports, config: { op } } = context, { print, sign = print, of }: Operation = operations[op], a = ports.a.value, b = instruments.sample(context, "b"), alone = unary(op);
    const result = context.outputs.result, wave = (value: Either | null) => isSound(value) ? instruments.ripple(value) : () => value ?? 0, x = wave(a), y = wave(b);
    const keys = (label: string, group: Table<Operation>) => ({ label, options: Object.keys(group), labels: Object.values(group).map(({ print }) => print) });
    return [
      instruments.mount(register({
        a, b, sign, alone, typed: !ports.b.connected, result: !isSound(result) ? result : alone || b !== null ? t => of(x(t), y(t)) : x, fault: result === null && context.error,
      }), { a: first, b: second }, { result: total }),
      ui.select("op", { groups: [keys("A and B", pairs), keys("A only", singles)] }),
    ];
  },
});
