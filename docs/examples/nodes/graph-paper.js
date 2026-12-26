import { input, instruments, number, ui, setting } from "@gemma/core";

const width = 240, height = 96, cell = 20;

export default {
  name: "Graph Paper",
  description: "Shows a number as a bar on ruled paper",
  accent: "#f0a35e",
  settings: { square: setting(number(), 20) },
  inputs: { value: input(number(), 130, "The number to show.") },
  display({ config, ports }) {
    const value = Math.max(0, ports.value.value ?? 0);
    const { square, squares } = instruments.ruling(config.square, value / (width / cell));
    const paper = instruments.face(width, height, ({ draw, text }) => {
      draw.rect(0, 0, width, height, { radius: 4, fill: instruments.paper });
      for (let x = cell; x < width; x += cell) draw.rect(x, 0, 1, height, { fill: "#00000018" });
      draw.rect(0, 20, (value / square) * cell, 24, { fill: "#d8412f" });
      for (const i of [2, 4, 6, 8]) {
        text(instruments.markText(i * square), i * cell, 58, instruments.legend, 11);
      }
    });
    const keys = instruments.zoomBed(square, squares).left(width - 58).top(height - 32);
    return [ui.fixed(width, height, paper.child(keys)), ui.number("value", { min: 0 })];
  },
};
