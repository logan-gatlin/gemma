import { input, instruments, number, output, ui } from "@gemma/core";

function road(way) {
  return instruments.screen(40, ({ draw, line, width, height }) => {
    line(14, height / 2, width - 14, height / 2, instruments.low, 1.5);
    if (!way) return;
    const x = 14 + (width - 28) * (way.elapsed % 1);
    draw.circle(x, height / 2, 6, { fill: instruments.amber });
  });
}

export default {
  name: "Courier",
  description: "Bring a number to the other side, later",
  accent: "#ffbc73",
  delay: "wait",
  inputs: {
    value: input(number(), null, "The number to bring."),
    wait: input(number(), 2, "How long the way takes, in seconds."),
  },
  outputs: { value: output(number(), "The number on the other side.") },
  execute({ inputs }) {
    return { value: inputs.value };
  },
  display({ delayCycle }) {
    return [
      ui.ports(road(delayCycle(1)), { input: "value", output: "value" }),
      ui.number("wait", { min: 0, format: "duration" }),
    ];
  },
};
