import { input, instruments, number, ui } from "@gemma/core";

function tank(full) {
  return instruments.screen(100, ({ draw, note, width }) => {
    if (full === null) return note("—");
    const high = 84 * Math.min(1, full);
    draw.rect(8, 92 - high, width - 16, high, { radius: 4, fill: "#4aa8e0" });
  });
}

export default {
  name: "Tank",
  inputs: { water: input(number(), 30), size: input(number(), 80) },
  outputs: { full: number() },
  execute({ inputs: { water, size } }) {
    if (water === null || size === null) return null;
    if (size <= 0) throw "A tank needs a size above 0";
    return { full: water / size };
  },
  display({ output }) {
    return [
      ui.ports(tank(output("full")), { output: "full" }),
      ui.number("water", { min: 0, unit: "l" }),
      ui.number("size", { min: 1, unit: "l" }),
    ];
  },
};
