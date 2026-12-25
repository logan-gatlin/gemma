import { instruments, ui } from "@gemma/core";

const { amber, legend } = instruments;
const box = (x, y) => [x - 34, y - 14, 68, 28];
const bend = (x, y) => `M${x - 34} ${y + 8}q17 -30 34 -8t34 -8`;
const leaf = (x, y) => `M${x} ${y - 14}l16 14l-16 14l-16 -14Z`;

const tools = {
  well: (p, x, y) => p.well(...box(x, y)),
  slip: (p, x, y) => p.slip(...box(x, y)),
  opening: (p, x, y) => p.opening(...box(x, y)),
  lip(p, x, y) {
    p.opening(...box(x, y), { fill: "#5b777c" });
    p.lip(...box(x, y));
  },
  tape: (p, x, y) => p.tape(...box(x, y)),
  rod: (p, x, y) => p.rod(x - 32, y + 8, x + 32, y - 8, 7),
  wire: (p, x, y) => p.wire(bend(x, y), 5, "brass"),
  disc(p, x, y) {
    p.disc(x - 16, y, 12);
    p.disc(x + 16, y, 12, "brass");
  },
  screw: (p, x, y) => p.screw(x, y, 6),
  handle(p, x, y) {
    p.handle(x - 30, y - 12, 24, 24, 4, false);
    p.handle(x + 6, y - 12, 24, 24, 4, true);
  },
  bead(p, x, y) {
    p.bead([x - 16, y], 9, false, amber);
    p.bead([x + 16, y], 9, true, amber);
  },
  driven: (p, x, y) => p.driven(leaf(x, y)),
  cast: (p, x, y) => p.draw.rect(...box(x, y), { radius: 4, fill: "#f4f1e6", shadow: p.cast(5) }),
};

const columns = 3, wide = 100, high = 62, width = columns * wide;
const names = Object.keys(tools), height = Math.ceil(names.length / columns) * high;

export default {
  name: "Workbench",
  description: "Every tool for drawing metal, paper and glass",
  accent: "#d9a656",
  display() {
    return [ui.fixed(width, height, instruments.face(width, height, p => {
      names.forEach((name, i) => {
        const x = (i % columns + 0.5) * wide, y = Math.floor(i / columns) * high + 20;
        tools[name](p, x, y);
        p.text(x, y + 32, name, legend, 12);
      });
    }))];
  },
};
