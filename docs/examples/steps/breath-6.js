import { choice, input, number, ui, setting } from "@gemma/core";

const ways = {
  Calm: turns => 0.5 - 0.5 * Math.cos(2 * Math.PI * turns),
  Steady: turns => 1 - Math.abs(1 - 2 * (turns % 1)),
};

export default {
  name: "Breath",
  settings: { way: setting(choice(...Object.keys(ways)), "Calm") },
  inputs: { pace: input(number(), 12) },
  outputs: { level: number() },
  execute({ inputs, config }) {
    if (inputs.pace === null) return null;
    const minutes = performance.now() / 1000 / 60;
    return { level: ways[config.way](inputs.pace * minutes) };
  },
  display() {
    return [
      ui.readout({ output: "level" }),
      ui.number("pace"),
      ui.select("way"),
    ];
  },
};
