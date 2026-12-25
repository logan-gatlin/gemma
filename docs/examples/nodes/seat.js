import { choice, color, integer, output, string } from "@gemma/core";

export default {
  name: "Seat",
  description: "A seat in a train, and the light above it",
  accent: "#f0a35e",
  config: { wagon: "Quiet", row: 12, light: [1, 0.8, 0.5] },
  validate: {
    wagon: choice("Quiet", "Family", "Dining"),
    row: integer({ min: 1, max: 40 }),
    light: color(3),
  },
  outputs: {
    place: output(string(), "The seat in words."),
    light: output(color(3), "The color of the lamp."),
  },
  execute({ config: { wagon, row, light } }) {
    return { place: `${wagon} wagon, row ${row}`, light };
  },
};
