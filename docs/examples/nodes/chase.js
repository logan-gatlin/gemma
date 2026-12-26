import { delta, input, instruments, number, output, ui } from "@gemma/core";

const seconds = 5;

function plot(points) {
  return instruments.screen(90, ({ trace, width, height }) => {
    if (points.length < 2) return;
    const line = points.map(([age, value]) =>
      `${width - (age / seconds) * width} ${height - 8 - (value / 100) * (height - 16)}`);
    trace("M" + line.join("L"), instruments.mint);
  });
}

export default {
  name: "Chase",
  description: "Follow a number, half of the way in every tenth of a second",
  accent: "#7bbcff",
  inputs: { target: input(number(), 0, "The number to follow.") },
  outputs: { value: output(number(), "The number that comes after it.") },
  execute({ target }, { value: last = target, points = [] }) {
    if (target === null) return null;
    const next = target + (last - target) * 0.5 ** (delta() / 0.1);
    const value = Math.abs(next - target) < 0.001 ? target : next;
    const older = points.map(([age, value]) => [age + delta(), value]);
    return { value, points: [...older.filter(([age]) => age <= seconds), [0, value]] };
  },
  display({ outputs }, { points = [] }) {
    return [
      plot(points),
      ui.number("target", { min: 0, max: 100 }),
      ui.ports(ui.readout(outputs.value), { output: "value" }),
    ];
  },
};
