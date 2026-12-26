import { instruments, number, output, ui, setting } from "@gemma/core";

export default {
  name: "Dimmer",
  description: "A number from 0 to 1, set with a fader",
  accent: "#ffcf6b",
  settings: { level: setting(number(), 0.6) },
  outputs: { level: output(number(), "How far the fader is pushed.") },
  execute({ config }) {
    return { level: config.level };
  },
  actions: {
    push({ start, dx, moved }) {
      const share = 1 / instruments.faderTravel;
      return { level: moved(start.level, dx, share, { min: 0, max: 1, stops: [0.5] }) };
    },
  },
  display({ config: { level } }) {
    const text = `${Math.round(100 * level)} %`;
    const fader = instruments.fader({ at: level, text, mark: 0.5, drag: ui.action("push") });
    return [ui.ports(fader, { output: "level" })];
  },
};
