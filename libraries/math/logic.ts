import { all } from "@gemma/core";
import { mapColumn, mask } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const ops = ["AND", "OR", "XOR", "NOT"] as const;
const width = 212, height = 95, y = height / 2, top = 22, bottom = height - top;

type Signal = boolean | null | undefined;
const name = (value: Signal) => value == null ? null : value ? "True" : "False";

function gate(a: Signal, b: Signal, result: Signal, op: typeof ops[number]) {
  const x = 141, lens = 33, unary = op === "NOT", curved = op === "OR" || op === "XOR", pins = unary ? [0] : [-7, 7];
  const panel = canvas(width, height, p => {
    const lead = (d: string, value: Signal) => {
      p.path(d, { stroke: "#2a3438", width: 6 });
      p.path(d, { stroke: value ? "#74e4cb" : "#5a6a6e", width: 2.5, glow: value ? 5 : 0 });
    };
    pins.forEach((offset, i) => {
      const at = i ? bottom : top, signal = i ? b : a, end = y + offset;
      lead(`M3 ${at}H64L${64 + Math.abs(end - at)} ${end}H${x}`, signal);
      p.rect(6, at - 14, 52, 28, "glass");
      p.show(name(signal), 6, at - 14, 52, 28, { size: 13, color: signal ? "cable" : "quiet" });
    });
    lead(`M${x} ${y}H${width - 3}`, result);
    p.circle(x, y, 42, { fill: "steel", lift: 2 });
    p.circle(x, y, lens + 3, "hole");
    p.circle(x, y, lens, { fill: result ? ["#beffec", "#74e4cb"] : ["#1c2729", "#465757"], glow: result ? 10 : 0 });
    const color = result ? "#12493f" : result == null ? "#869694" : "#e4eeeb";
    const mark = (d: string) => p.path(`M${x} ${y}${d}`, { stroke: color, width: 2.5 });
    if (unary) {
      mark("m-13-14v28l22-14z");
      p.circle(x + 13.5, y, 4.5, { stroke: color, width: 2.5 });
    } else if (op === "AND") mark("m-13-13h14a13 13 0 0 1 0 26h-14z");
    else mark("m-13-13q21 0 29 13q-8 13-29 13q10-13 0-26z");
    if (op === "XOR") mark("m-18-13q10 13 0 26");
    for (const dy of pins) {
      const back = curved ? (op === "XOR" ? -18 : -13) + 5 * (1 - (dy / 13) ** 2) : -13;
      mark(`m${-Math.sqrt(lens ** 2 - dy ** 2)} ${dy}H${x + back}`);
    }
    mark(`m${unary ? 18 : curved ? 16 : 14} 0H${x + lens}`);
    p.show(name(result), x - 21, y + 14, 42, 16, { color, size: 11 });
  }).ports({ input: "a", at: top / height }).ports({ output: "result" });
  panel.ports({ input: "b", at: bottom / height });
  return unary ? panel.hide("b") : panel;
}

type Row = {
  /** The first signal. */
  a: boolean | null;
  /** The second signal. */
  b: boolean | null;
};

type Result = {
  /** Whether the rule holds for the signals. */
  result: boolean | null;
};

export default class Logic {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 4.5h4v9h-4M5.5 9h3"/><circle cx="12.7" cy="9" r="4.2" fill="currentColor" stroke="none"/>
    </svg>`,
    accent: "#c5acff",
    name: "Logic", description: "Combine true and false signals, or invert one",
    tags: ["and", "boolean", "or", "xor", "not", "logic gate", "both", "all", "any", "conditions", "if"],
  };
  op: typeof ops[number] = "AND";

  execute(given: readonly Row[]): readonly Result[] {
    const op = this.op;
    const combine = (a: boolean, b?: boolean | null) => op === "AND" ? a && !!b : op === "OR" ? a || !!b : op === "XOR" ? a !== b : !a;
    const mapped = mapColumn<Logic>(given, ["a", "b"], () => {
      const a = mask("a"), b = op === "NOT" ? null : mask("b");
      if (a?.length !== given.length || op !== "NOT" && b?.length !== given.length) return null;
      return { result: a.map((value, i) => combine(value!, b?.[i])) };
    });
    if (mapped) return mapped;
    return given.map(({ a, b }) => {
      if (a === null || op !== "NOT" && b === null) return { result: null };
      return { result: combine(a, b) };
    });
  }

  display({ a, b }: Row) {
    const { outputs, index } = all<Logic>(), result = outputs[index]?.result;
    return plate(gate(a, b, result, this.op), field("op", { label: "" }));
  }
}
