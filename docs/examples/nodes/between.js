import { color, input, instruments, number, output, ui } from "@gemma/core";

export default {
  name: "Between",
  description: "A color between two others",
  accent: "#e58fc0",
  inputs: {
    from: input(color(3), [0.86, 0.2, 0.5], "The color at 0."),
    to: input(color(3), [1, 0.78, 0.3], "The color at 1."),
    share: input(number(), 0.5, "How far to go from the first to the second."),
  },
  outputs: { color: output(color(3), "The color in between.") },
  execute({ inputs: { from, to, share } }) {
    if (!from || !to || share === null) return null;
    return { color: from.map((start, i) => start + (to[i] - start) * share) };
  },
  display(context) {
    const field = name => ui.ports(instruments.colorField(context, name), { input: name });
    return [
      field("from"),
      field("to"),
      ui.number("share", { min: 0, max: 1, step: 0.01, span: [0, 1] }),
      ui.readout({ output: "color" }, { height: 40 }),
    ];
  },
};
