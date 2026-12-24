import { choice, input, instruments, number } from "@gemma/core";

function modulo(a, b) {
  const rest = a % b, n = rest && rest < 0 !== b < 0 ? rest + b : rest;
  return n === b ? 0 : n;
}

const pairs = {
  add: { print: "+", of: (a, b) => a + b },
  subtract: { print: "−", of: (a, b) => a - b },
  multiply: { print: "×", of: (a, b) => a * b },
  divide: { print: "÷", of: (a, b) => a / b, fault: (a, b) => b === 0 && "B must not be 0" },
  mod: { print: "mod", of: modulo, fault: (a, b) => b === 0 && "B must not be 0" },
  power: {
    print: "Aᴮ", sign: "^", of: (a, b) => a ** b,
    fault: (a, b) => a === 0 && b < 0 ? "A must not be 0" : a < 0 && !Number.isInteger(b) && "B must be whole",
  },
  min: { print: "min", of: Math.min },
  max: { print: "max", of: Math.max },
};
const singles = {
  negate: { print: "−A", sign: "−", of: a => -a },
  abs: { print: "abs", of: Math.abs },
  floor: { print: "floor", of: Math.floor, whole: true },
  ceil: { print: "ceil", of: Math.ceil, whole: true },
  round: { print: "round", of: Math.round, whole: true },
  sqrt: { print: "√A", sign: "√", of: Math.sqrt, fault: a => a < 0 && "A must be 0 or more" },
  exp: { print: "eᴬ", sign: "e^", of: Math.exp },
  ln: { print: "ln", of: Math.log, fault: a => a <= 0 && "A must be above 0" },
};
const operations = { ...pairs, ...singles }, names = Object.keys(operations);
const unary = op => Object.hasOwn(singles, op);

function calculate(op, a, b) {
  if (op == null || a == null || (!unary(op) && b == null)) return { value: null };
  const { of, fault } = operations[op], reason = fault?.(a, b);
  if (reason) return { value: null, fault: reason };
  const value = of(a, b);
  if (!Number.isFinite(value)) return { value: null, fault: "Too large" };
  return { value: value === 0 ? 0 : value };
}

export default {
  name: "Math", accent: "#61e3c2",
  description: "Arithmetic, powers and rounding on one or two numbers",
  tags: ["+", "-", "*", "×", "/", "÷", "%", "^", "add", "plus", "sum", "subtract", "minus", "difference", "multiply", "times", "product", "divide",
    "quotient", "ratio", "modulo", "modulus", "remainder", "wrap", "cycle", "power", "exponent", "minimum", "maximum",
    "negate", "invert", "absolute", "floor", "ceiling", "round", "square root", "exponential", "logarithm"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M5 2.2v5.6M2.2 5h5.6M10.6 5h5.2M3 11l4 4M7 11l-4 4M10.6 13h5.2M13.2 10.2v.1M13.2 15.7v.1"/>
  </svg>`,
  inputs: { a: number(), b: number(), op: input(choice(...names), "add") },
  when: { b: { op: Object.keys(pairs) } },
  outputs: { value: number() },
  labels: { inputs: { op: "Operation" }, outputs: { value: "Result" } },
  execute({ inputs: { a, b, op } }) {
    return { value: calculate(op, a, b).value };
  },
  display(context) {
    const op = instruments.sample(context, "op"), { print, sign = print, whole } = operations[op] ?? {};
    const { ports } = context, a = ports.a.value, b = ports.b.value;
    const strip = group => Object.entries(group).map(([name, { print }]) => [name, print]);
    return [
      instruments.calculation({
        a, b, sign, unary: unary(op), result: context.output("value"),
        fault: instruments.lacking(ports, ["op"]) ?? calculate(op, a, b).fault,
        format: whole ? "integer" : "default",
      }),
      instruments.sheets(context, "op", [
        { label: "A and B", options: strip(pairs) }, { label: "A only", options: strip(singles) },
      ]),
    ];
  },
};
