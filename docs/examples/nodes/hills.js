import { array, input, number, output, ui } from "@gemma/core";
import { path, through } from "@gemma/graphics";

export default {
  name: "Hills",
  description: "A soft line through the numbers of a list",
  accent: "#7fd8b4",
  inputs: {
    heights: input(array(number()), [0, 180, 40, 120, -60], "How high each hill is."),
    width: input(number(), 1200, "How far it is from the first hill to the last."),
  },
  outputs: { path: output(path(), "The line over the hills.") },
  execute({ inputs: { heights, width } }) {
    if (width === null || !(heights?.length > 1)) return null;
    const step = width / (heights.length - 1);
    const left = -width / 2;
    const tops = heights.map((height, i) => [left + i * step, height]);
    return { path: { contours: [through(tops)] } };
  },
  display({ ports }) {
    return [
      ui.ports(ui.readout(ports.heights.value?.length), { input: "heights", output: "path" }),
      ui.number("width", { min: 0, step: 10 }),
    ];
  },
};
