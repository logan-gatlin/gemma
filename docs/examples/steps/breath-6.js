import { choice, input, now, number, ui } from "@gemma/core";

const ways = {
  Calm: turns => 0.5 - 0.5 * Math.cos(2 * Math.PI * turns),
  Steady: turns => 1 - Math.abs(1 - 2 * (turns % 1)),
};

export default {
  name: "Breath",
  inputs: { pace: input(number(), 12) },
  config: { way: "Calm" },
  validate: { way: choice(...Object.keys(ways)) },
  outputs: { level: number() },
  execute({ inputs, config }) {
    if (inputs.pace === null) return null;
    const minutes = now() / 60;
    return { level: ways[config.way](inputs.pace * minutes) };
  },
  display() {
    return [
      ui.readout({ output: "level" }),
      ui.number("pace"),
      ui.select("way", { options: Object.keys(ways) }),
    ];
  },
};
