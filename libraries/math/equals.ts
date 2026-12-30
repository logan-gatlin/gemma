import { all } from "@gemma/core";
import { equalValues } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

const width = 212, height = 88, y = height / 2, top = 19;

type Row = {
  /** The first value. */
  a: unknown;
  /** The value that should match it. */
  b: unknown;
};

type Result = {
  /** Whether both are the same. */
  result: boolean | null;
};

export default class Equals {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
      <path d="M3 6h12M3 12h12"/>
    </svg>`,
    accent: "#c5acff",
    name: "Equals", description: "Test whether two values match",
    tags: ["equal", "compare", "condition", "empty", "has value", "choice", "same", "exactly", "identical"],
  };

  execute(given: readonly Row[]): Result[] {
    return given.map(({ a, b }) => ({ result: equalValues(a, b) }));
  }

  display({ a, b }: Row) {
    const { outputs, index } = all<Equals>(), result = outputs[index]?.result;
    return plate(
      canvas(width, height, p => {
        p.rect(0, 0, width, height, "glass");
        for (const [value, at] of [[a, top], [b, height - top]] as const) {
          p.show(value, 10, at - 12, 116, 24, { size: 16 });
        }
        const lit = typeof result === "boolean", x = 168;
        p.path(`M130 ${top - 8}h5V${height - top + 8}h-5`, { stroke: "quiet", width: 1.6 });
        p.path(`M${x - 11} ${y - 6}h22m-22 12h22` + (result === false ? `M${x - 6} ${y + 13}l12 -26` : ""),
          { stroke: !lit ? "faint" : result ? "cable" : "fault", width: 4, glow: lit ? 6 : 0 });
      }).ports({ input: "a", at: top / height }).ports({ input: "b", at: 1 - top / height }).ports({ output: "result" }),
    );
  }
}
