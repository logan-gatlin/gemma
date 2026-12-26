import { choice, color, output, string, setting, number } from "@gemma/core";

export default {
  name: "Seat",
  description: "A seat in a train, and the light above it",
  accent: "#f0a35e",
  settings: {
    wagon: setting(choice("Quiet", "Family", "Dining"), "Quiet"),
    row: setting(number({ min: 1, max: 40, step: 1 }), 12),
    light: setting(color(), [1, 0.8, 0.5]),
  },
  outputs: {
    place: output(string(), "The seat in words."),
    light: output(color(), "The color of the lamp."),
  },
  execute({ config: { wagon, row, light } }) {
    return { place: `${wagon} wagon, row ${row}`, light };
  },
};
