import { any, array, choice, gp, instruments, inWords, number, output, ui, variadic, vector, withGaps } from "@gemma/core";
import { common, jackets } from "./lists.js";

const kinds = ["List", "Vector"];

function itemShape(shapes, connected) {
  const wired = Object.entries(shapes).map(([name, shape]) => connected.includes(name) ? shape : undefined);
  const type = common(wired, (a, b) => a.first === b.at
    ? `Item ${b.at} can be ${inWords(a.type)} or ${inWords(b.type)}`
    : `Item ${b.at} is ${inWords(b.type)}, but item ${a.first} is ${inWords(a.type)}`);
  return type ?? (connected.length ? any() : number());
}

const width = 212, pitch = instruments.jack;

function loom(live, bound) {
  const n = live.length, height = Math.max(1, n) * pitch, y = height / 2;
  return ui.fixed(width, height, instruments.face(width, height, p => {
    const { draw, path } = p, { linear } = gp;
    p.opening(0, 0, width, height, { fill: "#2a3439" });
    if (!n) {
      for (const [left, right] of [[3.5, width / 2 - 20], [width / 2 + 20, width - 3.5]]) {
        p.line(left, y + 1, right, y + 1, "#435055", 5);
        p.line(left, y, right, y, "#131c20", 5);
      }
      p.trace(`M${width / 2 - 5} ${y - 8}h-5v16h5m10 0h5v-16h-5`, instruments.mint, 2);
      p.lip(0, 0, width, height, { ends: 4 });
      return;
    }
    const step = Math.min(4.6, 26 / n), thick = Math.min(4.4, step + 1), half = (n - 1) * step / 2 + thick / 2;
    let shade = "", light = "";
    const runs = live.map((_, i) => {
      const from = (i + 0.5) * pitch, to = y + (i - (n - 1) / 2) * step;
      const run = drop => `M0 ${from + drop}H14C78 ${from + drop} 62 ${to + drop} 126 ${to + drop}H${width}`;
      shade += run(1.6);
      light += run(-0.25 * thick);
      return run(0);
    });
    path(shade, "#000000b0", thick + 1);
    runs.forEach((run, i) => path(run, live[i] ? jackets[i % jackets.length] : "#59656a", thick));
    path(light, "#ffffff48", 0.25 * thick);
    const sleeve = instruments.travel("sleeve", bound ? 118 : width + 8);
    const band = (x, over, wide, radius, lift) => {
      draw.rect(x, y - half - over, wide, 2 * (half + over), { radius, fill: "#0a0d0e", shadow: p.cast(lift) });
      const rim = lift > 1 ? 0.8 : 0.6;
      draw.rect(x + rim, y - half - over + rim, wide - 2 * rim, 2 * (half + over - rim), { radius: radius - (lift > 1 ? 0.5 : 0.4), fill: linear("#fbfcf9", "#a5afb2") });
    };
    for (const x of [136, 176]) if (x <= sleeve) band(x, 1.8, 5.4, 1.6, 1);
    if (sleeve < width) {
      p.rod(sleeve + half + 5, y, width + 4, y, 2 * half + 7);
      band(sleeve, 6, 9, 2.5, 1.4);
    }
    p.lip(0, 0, width, height, { ends: 4 });
  }));
}

export default {
  name: "List",
  config: { kind: "List" },
  validate: { kind: choice(...kinds) },
  inputs: ({ config }) => ({ in: variadic(config.kind === "Vector" ? number() : any(), null, "One item of the list.") }),
  labels: ({ config }) => ({ inputs: { in: "Item" }, outputs: { value: config.kind } }),
  outputs({ shapes, connected, config }) {
    const count = Object.keys(shapes).length;
    const value = config.kind === "Vector" ? vector(count) : array(itemShape(shapes, connected), count);
    return { value: output(value, "All items as one list, from top to bottom.") };
  },
  execute({ inputs, config }) {
    const value = Object.values(inputs);
    return config.kind === "Vector" && value.includes(null) ? null : { value: withGaps(value) };
  },
  display({ ports, config }) {
    const wires = Object.entries(ports), add = instruments.addInput("in");
    const board = wires.reduce((part, [input], i) => ui.ports(part, { input, at: (i + 0.5) / wires.length }),
      loom(wires.map(([, { value }]) => value !== null), config.kind === "Vector"));
    return [ui.column([ui.ports(board, { output: "value" }), ui.select("kind", { options: kinds }), add], { gap: "normal" })];
  },

  description: "Join values of one type into a list",
  tags: ["array", "vector", "numbers", "colors", "texts", "combine", "join", "components", "combine xyz", "join geometry"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
  </svg>`,
  accent: "#ffc476",
};
