import { boolean, input, instruments, node, number, output, ui } from "@gemma/core";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 4v10M7 4v10M11 4v10M15 4v10M1 13L17 5"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Counter", description: "Count how often a signal turns on, until reset",
  tags: ["add", "rise", "count", "reset", "increment", "tally", "clicks", "how many times", "presses"],
  remembers: true,
  inputs: {
    trigger: input(boolean(), null, "Adds one each time this turns on."),
    reset: input(boolean(), false, "Goes back to 0 and stays there while this is on.", { role: "optional" }),
  },
  outputs: { total: output(number(), "The count so far.") },
  execute({ inputs, previous, rises }) {
    const count = previous?.outputs.total ?? 0;
    return { total: inputs.reset ? 0 : count + (rises("trigger") ? 1 : 0) };
  },
  display({ outputs }) {
    const total = ui.readout(outputs.total, { width: 166, height: 72, size: 38, format: "integer" });
    return [instruments.mount(total, { trigger: 14, reset: 14 + instruments.jack }, { total: 36 })];
  },
});
