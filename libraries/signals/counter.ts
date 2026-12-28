import { boolean, input, node, number, output, optional } from "@gemma/core";
import { rises } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 4v10M7 4v10M11 4v10M15 4v10M1 13L17 5"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Counter", description: "Count how often a signal turns on, until reset",
  tags: ["add", "rise", "count", "pulse count", "reset", "increment", "tally", "clicks", "how many times", "presses"],
  inputs: {
    trigger: input(boolean(), null, "Adds one each time this turns on."),
    reset: input(optional(boolean()), false, "Goes back to 0 and stays there while this is on."),
  },
  outputs: { total: output(number(), "The count so far.") },
  execute(given, last) {
    return { total: given.reset ? 0 : (last.total ?? 0) + Number(rises(given, last, "trigger")) };
  },
  display: ({ trigger, reset }, { total }) => plate(canvas(180, 80, p => {
    p.show(trigger ?? false, 0, 0, 36, 34);
    p.show("↺", 0, 44, 36, 36, { size: 23, cursor: "pointer", fill: reset ? "down" : "key", onDrag: { reset: ({ held }) => held } });
    p.show(total, 44, 0, 136, 80, { size: 38, fill: "glass" });
  }).ports({ input: "trigger", at: 0.21 }).ports({ input: "reset", at: 0.78 }).ports({ output: "total" })),
});
