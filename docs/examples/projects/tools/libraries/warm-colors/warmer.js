import { color, input, number, ui } from "@gemma/core";
import { toward } from "./toward.js";

export default {
  name: "Warmer",
  description: "Bring a color nearer to a fire",
  inputs: {
    color: input(color(), null, "The color to change."),
    share: input(number(), 0.3, "How far it goes, from 0 to 1."),
  },
  outputs: { color: color() },
  execute({ inputs }) {
    if (!inputs.color) return null;
    return { color: toward(inputs.color, [1, 0.25, 0.03], inputs.share) };
  },
  display: () => [
    ui.readout({ output: "color" }),
    ui.number("share", { step: 0.01, min: 0, max: 1 }),
  ],
};
