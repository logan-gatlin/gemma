import { instruments, ui } from "@gemma/core";

const names = [
  "ink", "legend", "odd", "paper", "ivory", "mint", "amber", "red",
  "low", "dim", "grid", "glass",
];
const width = 264, high = 26;

export default {
  name: "Palette",
  description: "The colors that Gemma's own nodes are drawn with",
  accent: "#ffb45f",
  display() {
    const rows = Math.ceil(names.length / 2);
    return [ui.fixed(width, rows * high, instruments.face(width, rows * high, p => {
      names.forEach((name, i) => {
        const x = i < rows ? 2 : width / 2 + 2, y = (i % rows) * high + 3;
        const color = instruments[name];
        p.draw.rect(x, y, 44, 20, { radius: 4, fill: color, stroke: "#00000030" });
        p.text(name, x + 54, y + 15, instruments.ink, 13, "start");
      });
    }))];
  },
};
