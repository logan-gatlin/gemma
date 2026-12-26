import { gp, input, number, output, ui } from "@gemma/core";

const width = 212, height = 84, middle = 34;
const left = 48, right = 194, low = -20, high = 40;
const place = heat => left + ((right - left) * (heat - low)) / (high - low);

function glass(heat) {
  return gp.canvas(({ draw }) => {
    for (let mark = low; mark <= high; mark += 5) {
      const x = place(mark), long = mark % 20 === 0;
      draw.line(x, 48, x, long ? 58 : 53, { color: "#53605f" });
      if (long) draw.text(mark, x, 74, { size: 13, color: "#53605f", align: "middle" });
    }
    const shadow = { y: 1, blur: 2, color: "#00000040" };
    draw.rect(20, middle - 7, 184, 14, { radius: 7, fill: "#ffffff", shadow });
    const end = heat === null ? 24 : Math.max(left, Math.min(right, place(heat)));
    draw.rect(24, middle - 4, end - 24, 8, { radius: 4, fill: "#d63a26" });
    draw.circle(24, middle, 15, { fill: gp.linear("#ff7a5c", "#c92f1c"), shadow });
  }, { width, height });
}

export default {
  name: "Thermometer",
  description: "Turn degrees Celsius into degrees Fahrenheit",
  accent: "#ff7a5c",
  inputs: { heat: input(number({ unit: "°C" }), 21, "The temperature in degrees Celsius.") },
  outputs: { fahrenheit: output(number(), "The same temperature in degrees Fahrenheit.") },
  execute({ inputs: { heat } }) {
    if (heat === null) return null;
    return { fahrenheit: heat * 1.8 + 32 };
  },
  display({ ports, outputs }) {
    const face = ui.fixed(width, height, glass(ports.heat.value));
    return [
      face,
      ui.number("heat", { min: low, max: high, step: 0.5 }),
      ui.ports(ui.readout(outputs.fahrenheit, { unit: "°F" }), { output: "fahrenheit" }),
    ];
  },
};
