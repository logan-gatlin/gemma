import { input, instruments, number, ui, setting, string } from "@gemma/core";
import { drive } from "@gemma/core/internal.ts";

export default {
  name: "Turn Knob",
  description: "Turn knob 21 of a synthesizer",
  accent: "#ffb45c",
  drives: true,
  settings: { device: setting(string(), "") },
  inputs: { value: input(number(), 0, "How far it is turned, from 0 to 1.") },
  execute({ value, device }) {
    if (device && value !== null) drive(`Knob 21 to ${device}`, value);
    return null;
  },
  display({ config: { device } }) {
    const choose = ui.device("device", "midi");
    return [
      ui.number("value", { min: 0, max: 1, step: 0.01 }),
      instruments.springKeys([[choose, device || "Choose a device"]]),
    ];
  },
};
