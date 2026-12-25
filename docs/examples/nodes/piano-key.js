import { instruments, number, output, ui } from "@gemma/core";

const width = 372;

export default {
  name: "Piano Key",
  description: "The pitch of a key on the piano, in hertz",
  accent: "#ffb45f",
  config: { key: 69 },
  validate: { key: number() },
  outputs: { pitch: output(number(), "How often the string swings in a second.") },
  execute({ config }) {
    return { pitch: 440 * 2 ** ((config.key - 69) / 12) };
  },
  actions: {
    press: ({ x, y }) => ({ key: instruments.keyAt(x, y, width) }),
  },
  display({ config, output }) {
    const keys = instruments.piano(width, new Set([config.key]), { play: ui.action("press") });
    return [
      ui.ports(keys, { output: "pitch" }),
      ui.row([
        ui.readout(instruments.noteName(config.key)),
        ui.readout(output("pitch"), { unit: "Hz" }),
      ]),
    ];
  },
};
