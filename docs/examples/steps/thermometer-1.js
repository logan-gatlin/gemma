import { gp, input, number, ui } from "@gemma/core";

const width = 212, height = 84, middle = 34;

function glass() {
  return gp.canvas(({ draw }) => {
    draw.rect(20, middle - 7, 184, 14, { radius: 7, fill: "#ffffff" });
    draw.circle(24, middle, 15, { fill: "#d63a26" });
  }, { width, height });
}

export default {
  name: "Thermometer",
  inputs: { heat: input(number({ unit: "°C" }), 21) },
  display: () => [
    ui.fixed(width, height, glass()),
    ui.number("heat", { min: -20, max: 40, step: 0.5 }),
  ],
};
