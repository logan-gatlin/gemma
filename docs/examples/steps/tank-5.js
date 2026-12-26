import { input, instruments, number, ui } from "@gemma/core";

function tank(full, error) {
  return instruments.screen(100, ({ draw, note, width }) => {
    if (error) return note(error);
    if (full === null) return note("—");
    const high = 84 * Math.min(1, full);
    const fill = full > 1 ? instruments.red : "#4aa8e0";
    draw.rect(8, 92 - high, width - 16, high, { radius: 4, fill });
  });
}

export default {
  name: "Tank",
  inputs: { water: input(number({ unit: "l" }), 30), size: input(number({ unit: "l" }), 80) },
  outputs: { full: number() },
  execute({ inputs: { water, size } }) {
    if (water === null || size === null) return null;
    if (size <= 0) throw "A tank needs a size above 0";
    return { full: water / size };
  },
  display({ outputs, error }) {
    return [
      ui.ports(tank(outputs.full, error), { output: "full" }),
      ui.number("water", { min: 0 }),
      ui.number("size", { min: 1 }),
    ];
  },
};
