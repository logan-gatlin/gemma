import { any, boolean, equalValues, input, node, output } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";

const width = 212, height = 88, y = height / 2, top = 19;

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
    <path d="M3 6h12M3 12h12"/>
  </svg>`,
  accent: "#c5acff",
  name: "Equals", description: "Test whether two values match",
  tags: ["equal", "compare", "condition", "empty", "has value", "choice", "same", "exactly", "identical"],
  inputs: {
    a: input(any(), null, "The first value."),
    b: input(any(), null, "The value that should match it."),
  },
  outputs: { result: output(boolean(), "Whether both are the same.") },
  execute: ({ a, b }) => ({ result: equalValues(a, b) }),
  display: ({ a, b }, { result }) => plate(
    canvas(width, height, p => {
      p.path(`M102 ${top}H117V${height - top}H102M117 ${y}H134`, { stroke: "quiet", width: 2 });
      for (const [value, at] of [[a, top], [b, height - top]] as const) {
        p.rect(0, at - 17, 106, 34, "glass");
        p.show(value, 8, at - 12, 90, 24, { size: 15 });
      }
      p.rect(129, y - 23, 83, 46, { fill: "hole", radius: 10, lift: 1.5 });
      for (const [x, same, ink] of [[151, true, "cable"], [190, false, "fault"]] as const) {
        const lit = result === same;
        p.circle(x, y, 17, "glass");
        p.path(`M${x - 7} ${y - 4}h14m-14 8h14` + (same ? "" : `M${x - 4} ${y + 8}l8 -16`),
          { stroke: lit ? ink : "faint", width: 3, glow: lit ? 6 : 0 });
      }
    }).ports({ input: "a", at: top / height }).ports({ input: "b", at: 1 - top / height }).ports({ output: "result" }),
  ),
});
