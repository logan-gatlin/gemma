import { boolean, input, instruments, number, output, ui } from "@gemma/core";

const thrown = () => 1 + Math.floor(Math.random() * 6);

export default {
  name: "Dice",
  description: "A new number from 1 to 6 at every press",
  stateful: true,
  inputs: { roll: input(boolean(), false, "Throws the dice when this turns on.") },
  outputs: { eyes: output(number(), "A whole number from 1 to 6.") },
  execute({ previous, rises, rest }) {
    rest();
    const eyes = previous?.outputs.eyes ?? thrown();
    return { eyes: rises("roll") ? thrown() : eyes };
  },
  display: [
    ui.ports(ui.readout(ui.output("eyes")), { input: "roll", output: "eyes" }),
    instruments.springKeys([[ui.hold("roll"), "Roll"]]),
  ],
};
