import { input, instruments, number, output, ui } from "@gemma/core";

function plot(history) {
  return instruments.screen(90, ({ trace, width, height }) => {
    if (!history) return;
    const { points, now, span } = history;
    const line = points.map(([seconds, , value]) => {
      const x = width - ((now - seconds) / span) * width;
      const y = height - 8 - (value / 100) * (height - 16);
      return `${x} ${y}`;
    });
    trace("M" + line.join("L"), instruments.mint);
  });
}

export default {
  name: "Chase",
  description: "Follow a number, half of the way in every tenth of a second",
  accent: "#7bbcff",
  remembers: true,
  everyTick: true,
  inputs: { target: input(number(), 0, "The number to follow.") },
  outputs: { value: output(number(), "The number that comes after it.") },
  execute({ inputs: { target }, previous, delta, rest, recordTrace }) {
    if (target === null) return null;
    const last = previous?.outputs.value ?? target;
    let value = target + (last - target) * 0.5 ** (delta / 0.1);
    if (Math.abs(value - target) < 0.001) {
      value = target;
      rest();
    }
    recordTrace(target, value);
    return { value };
  },
  display({ outputs, trace }) {
    return [
      plot(trace),
      ui.number("target", { min: 0, max: 100 }),
      ui.ports(ui.readout(outputs.value), { output: "value" }),
    ];
  },
};
