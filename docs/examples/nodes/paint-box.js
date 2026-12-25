import { instruments } from "@gemma/core";

const { ivory, mint, amber, low } = instruments;
const curve = (x, y) => `M${x - 32} ${y + 6}q16 -28 32 -6t32 -6`;
const sound = t => Math.sin(Math.PI * t) * Math.sin(60 * t);

const tools = {
  line: (p, x, y) => p.line(x - 32, y + 8, x + 32, y - 8, ivory, 2),
  path: (p, x, y) => p.path(curve(x, y), mint, 2),
  trace: (p, x, y) => p.trace(curve(x, y), mint),
  guide: (p, x, y) => p.guide(curve(x, y), amber),
  graticule: (p, x, y) => p.graticule(x - 36, y - 16, x + 36, y + 16, 8, 4),
  span: (p, x, y) => p.span([x - 36, y], [x + 36, y], low),
  text: (p, x, y) => p.text(x, y + 5, "Words", ivory),
  note: (p, x, y) => p.note("Nothing here", { x, y, room: 96 }),
  number: (p, x, y) => p.number(12.5, { x: x - 36, y, width: 72, size: 20, unit: "s" }),
  value: (p, x, y) => p.value([3, 4], { x: x - 36, y, width: 72, size: 18 }),
  swatch: (p, x, y) => p.swatch([1, 0.6, 0.25], x - 26, y - 11, 52, 22),
  wave: (p, x, y) => p.wave(sound, x - 36, y, 72, 26, mint),
  lamp(p, x, y) {
    p.lamp(x - 18, y, true);
    p.lamp(x, y, false);
    p.lamp(x + 18, y, null);
  },
  cross: (p, x, y) => p.cross(x, y, ivory, 6),
  plus: (p, x, y) => p.plus(x, y, ivory, 8),
  head: (p, x, y) => p.head([x, y], 0, amber),
  ways: (p, x, y) => p.ways([x, y], 6, amber),
  rail: (p, x, y) => p.rail(x - 36, y - 5, 72, 10, 0.4, 0.5),
};

const columns = 3, wide = 106, high = 58;
const names = Object.keys(tools), rows = Math.ceil(names.length / columns);

export default {
  name: "Paint Box",
  description: "Every tool for drawing on a screen, and what it draws",
  accent: "#76f0cd",
  display() {
    return [instruments.screen(rows * high + 12, p => {
      names.forEach((name, i) => {
        const x = (i % columns + 0.5) * wide + 6, y = Math.floor(i / columns) * high + 28;
        tools[name](p, x, y);
        p.text(x, y + 32, name, low, 11);
      });
    }, columns * wide + 12)];
  },
};
