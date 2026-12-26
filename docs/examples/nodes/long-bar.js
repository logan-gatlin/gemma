import { gp, instruments, number, output, ui, setting } from "@gemma/core";

const width = 212, height = 58, left = 14, long = width - 2 * left;

function bar(value, scale) {
  const end = left + (long * value) / scale;
  return instruments.face(width, height, ({ well, draw, line, text, bead }) => {
    well(0, 0, width, height);
    for (let i = 0; i <= 5; i++) {
      const x = left + (long * i) / 5;
      line(x, 32, x, 38, instruments.low);
      text((scale * i) / 5, x, 51, instruments.low, 11);
    }
    draw.rect(left, 16, end - left, 8, { radius: 2, fill: instruments.mint });
    bead(end, 20, 8, false, instruments.amber);
  });
}

export default {
  name: "Long Bar",
  description: "A number above 0, set by pulling the end of a bar",
  accent: "#76f0cd",
  settings: { value: setting(number(), 7) },
  outputs: { value: output(number(), "How long the bar is.") },
  execute: ({ config }) => ({ value: config.value }),
  actions: {
    pull({ start, dx, data: scale, moved }) {
      return { value: moved(start.value, dx, scale / long, { min: 0 }) };
    },
  },
  display({ config: { value }, keep }) {
    const scale = keep(gp.roundUp(Math.max(1, value)), old => value <= old);
    const drawing = bar(value, scale).cursor("ew-resize").onDrag(ui.action("pull", scale));
    return [
      ui.ports(ui.fixed(width, height, drawing), { output: "value" }),
      ui.number("value", { min: 0 }),
    ];
  },
};
