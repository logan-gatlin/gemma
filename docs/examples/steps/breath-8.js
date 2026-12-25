import { choice, input, instruments, now, number, ui } from "@gemma/core";

const ways = {
  Calm: turns => 0.5 - 0.5 * Math.cos(2 * Math.PI * turns),
  Steady: turns => 1 - Math.abs(1 - 2 * (turns % 1)),
};

function lamp(level) {
  return instruments.screen(120, ({ draw, note, width, height }) => {
    if (level === null) return note("—");
    draw.circle(width / 2, height / 2, 20 + 32 * level, { fill: "#ffb45f30" });
    draw.circle(width / 2, height / 2, 12 + 22 * level, { fill: "#ffd9a0" });
  });
}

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
  display(context) {
    return [
      ui.ports(lamp(context.output("level")), { output: "level" }),
      ui.ports(instruments.encoder(context, "pace", { min: 0, max: 60 }), {
        input: "pace",
      }),
      ui.select("way", { options: Object.keys(ways) }),
    ];
  },
};
