import { input, instruments, number, output, ui, setting } from "@gemma/core";

const width = 212, height = 48, scale = 45;

function river(x) {
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.line(width / 2, 8, width / 2, height - 8, instruments.low);
    if (x !== null) p.bead(width / 2 + scale * x, height / 2, 9, false, instruments.amber);
  });
}

export default {
  name: "Boat",
  description: "A place that a hand sets and a stream moves",
  accent: "#7fd6d0",
  settings: { place: setting(number(), 0) },
  inputs: { stream: input(number(), 0, "How far the water has carried the boat.") },
  outputs: { x: output(number(), "Where the boat is. 0 is the middle.") },
  execute({ inputs: { stream }, config }) {
    return stream === null ? null : { x: config.place + stream };
  },
  actions: {
    row({ start, inputs, dx, moved }) {
      const x = moved(start.place + start.stream, dx, 1 / scale, { min: -1, max: 1 });
      return { place: x - inputs.stream };
    },
  },
  display({ outputs: { x } }) {
    const drawing = river(x).onDrag(x !== null && ui.action("row"));
    return [
      ui.ports(ui.fixed(width, height, drawing), { output: "x" }),
      ui.number("stream", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
