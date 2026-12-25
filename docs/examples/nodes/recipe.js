import { array, input, instruments, integer, number, output, string, ui } from "@gemma/core";

export default {
  name: "Recipe",
  description: "Shows a list of texts one at a time",
  accent: "#f0a35e",
  config: { step: 0 },
  validate: { step: integer({ min: 0 }) },
  view: ["step"],
  inputs: { steps: input(array(string()), null, "What to do, one text for every step.") },
  outputs: { count: output(number(), "How many steps there are.") },
  execute({ inputs: { steps } }) {
    return steps && { count: steps.length };
  },
  display({ config, ports }) {
    const steps = ports.steps.value ?? [], step = Math.min(config.step, steps.length - 1);
    const keys = [
      [ui.set("step", step - 1), "Back", step <= 0],
      [ui.set("step", step + 1), "Next", step >= steps.length - 1],
    ];
    return [
      ui.ports(ui.readout(steps[step] ?? null), { input: "steps", output: "count" }),
      instruments.springKeys(keys),
    ];
  },
};
