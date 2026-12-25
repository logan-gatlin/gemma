import { any, choice, createSound, gp, input, instruments, members, number, sound, ui, union } from "@gemma/core";

function modulo(a, b) {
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
};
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
};
const operations = { ...pairs, ...singles }, names = Object.keys(operations);
const unary = op => Object.hasOwn(singles, op);

const isSound = value => value?.sound !== undefined;
const both = levels => (...parts) => {
  const odd = parts.findIndex(part => !isSound(part) && part !== 0), heard = part => isSound(part);
  if (odd >= 0) return { fault: `${"AB"[odd]} must be a sound` };
  return { kind: "mix", from: parts.filter(heard), levels: levels.filter((_, i) => heard(parts[i])) };
};
const louder = (a, level) => ({ kind: "mix", from: [a], levels: [level] });
const sounding = {
  Add: both([1, 1]),
  Subtract: both([1, -1]),
  Multiply: (a, b) => isSound(a) && isSound(b) ? { kind: "product", from: [a, b] } : isSound(a) ? louder(a, b) : louder(b, a),
  Divide: (a, b) => isSound(b) ? { fault: "B must be a number" } : b === 0 ? { fault: "B must not be 0" } : louder(a, 1 / b),
  Negate: a => louder(a, -1),
};

function calculate(op, a, b) {
  if (a == null || (!unary(op) && b == null)) return { value: null };
  if (isSound(a) || !unary(op) && isSound(b)) return { value: null, ...sounding[op]?.(a, b) ?? { fault: "Not for a sound" } };
  const { of, fault } = operations[op], reason = fault?.(a, b);
  if (reason) return { value: null, fault: reason };
  const value = of(a, b);
  if (!Number.isFinite(value)) return { value: null, fault: "Too large" };
  return { value: value === 0 ? 0 : value };
}

const width = 212, height = 133, right = width - 12, first = 19, second = first + instruments.jack, rule = 83, total = 108;

function register({ a, b, sign = "", alone, typed, result, fault }) {
  const { amber, mint, low, dim, heard, ripple } = instruments;
  const glass = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.line(12, rule, right, rule, dim, 1.4);
    const figure = { x: 58, width: right - 58, size: 18, digits: 10, color: mint };
    const from = sign.length > 1 ? 72 : 40, wave = (of, y, height, weight) => p.wave(of, from, y, right - from, height, mint, weight);
    const show = (value, y) => heard(value) ? wave(ripple(value), y, 25) : p.number(value, { ...figure, y });
    show(a, first);
    if (!alone && !typed) show(b, second);
    const caret = sign === "^";
    p.text(12, (alone ? first : second) + (caret ? 11 : 6), sign, amber, caret ? 25 : sign.length > 1 ? 15 : 20, "start");
    if (fault) p.text(right, total + 5, fault, low, 14, "end", right - 12);
    else if (typeof result === "function") wave(result, total, 38, 2);
    else p.number(result, { x: 12, width: right - 12, y: total, size: 28, digits: 10, color: mint });
    const shut = instruments.travel("shutter", alone ? 32 : 0);
    if (shut > 0.5) p.shutter(3, second - 16, width - 6, shut);
  });
  const face = gp.div().sizeFull().relative().child(glass.absolute().inset(0));
  if (typed && !alone) face.child(instruments.inlay("b", b, { width: 154, height: 28, size: 18 }).absolute().left(54).top(second - 14));
  return ui.fixed(width, height, face);
}

export default {
  name: "Math", accent: "#61e3c2",
  description: "Arithmetic, powers and rounding on one or two numbers. Also mixes sounds, makes them louder and turns notes into hertz",
  tags: ["+", "-", "*", "×", "/", "÷", "%", "^", "add", "plus", "sum", "subtract", "minus", "difference", "multiply", "times", "product", "divide",
    "quotient", "ratio", "modulo", "modulus", "remainder", "wrap", "cycle", "power", "exponent", "minimum", "maximum",
    "negate", "invert", "absolute", "floor", "ceiling", "round", "square root", "exponential", "logarithm", "sound", "mix", "volume", "gain", "louder", "quieter", "fade",
    "note", "midi", "pitch", "frequency", "hertz", "hz", "integer", "whole number"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M5 2.2v5.6M2.2 5h5.6M10.6 5h5.2M3 11l4 4M7 11l-4 4M10.6 13h5.2M13.2 10.2v.1M13.2 15.7v.1"/>
  </svg>`,
  inputs: {
    a: [union(number(), sound()), "The first number or sound."],
    b: input(union(number(), sound()), 0, "The second number or sound."),
  },
  config: { op: "Add" },
  validate: { op: choice(...names) },
  when: { b: { op: Object.keys(pairs) } },
  outputs({ shapes, connected }) {
    const kinds = ["a", "b"].filter(key => connected.includes(key)).map(key => members(shapes[key])), may = kind => kinds.flat().includes(kind);
    const result = kinds.some(kind => kind.every(shape => shape === sound())) ? sound() : may(any()) ? any() : may(sound()) ? union(number(), sound()) : number();
    return { result: [result, "What comes out of the calculation."] };
  },
  execute({ inputs: { a, b }, config: { op } }) {
    const { value, kind, from, levels } = calculate(op, a, b);
    return { result: kind ? createSound(kind, { from, levels }) : value };
  },
  display(context) {
    const { ports, config: { op } } = context, { print, sign = print } = operations[op], a = ports.a.value, b = instruments.sample(context, "b"), alone = unary(op);
    const { kind, fault } = calculate(op, a, b), wave = value => isSound(value) ? instruments.ripple(value) : () => value;
    const mixed = kind && (([x, y]) => t => operations[op].of(x(t), y(t)))([wave(a), wave(b)]);
    const keys = (label, group) => ({ label, options: Object.keys(group), labels: Object.values(group).map(({ print }) => print) });
    return [
      instruments.mount(register({
        a, b, sign, alone, typed: !ports.b.connected, result: mixed ?? context.output("result"), fault,
      }), { a: first, b: second }, { result: total }),
      ui.select("op", { groups: [keys("A and B", pairs), keys("A only", singles)] }),
    ];
  },
};
