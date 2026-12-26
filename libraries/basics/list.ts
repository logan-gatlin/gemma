import { any, array, choice, gp, instruments, inWords, node, number, output, ui, variadic, vector, withGaps, type Kind, type Part, type Port } from "@gemma/core";
import { common, jackets } from "./lists.ts";

const kinds = ["List", "Vector"] as const;

function itemShape(shapes: readonly Kind[], names: readonly string[], connected: readonly string[]) {
  const wired = shapes.map((shape, i) => connected.includes(names[i]) ? shape : undefined);
  const type = common(wired, (a, b) => a.at === b.at
    ? `Item ${b.at} can be ${inWords(a.type)} or ${inWords(b.type)}`
    : `Item ${b.at} is ${inWords(b.type)}, but item ${a.at} is ${inWords(a.type)}`);
  return type ?? (connected.length ? any() : number());
}

const width = 212, pitch = instruments.jack;

function loom(live: readonly boolean[]) {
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
      const run = (drop: number) => `M0 ${from + drop}H14C78 ${from + drop} 62 ${to + drop} 126 ${to + drop}H${width}`;
      shade += run(1.6);
      light += run(-0.25 * thick);
      return run(0);
    });
    path(shade, "#000000b0", thick + 1);
    runs.forEach((run, i) => path(run, live[i] ? jackets[i % jackets.length] : "#59656a", thick));
    path(light, "#ffffff48", 0.25 * thick);
    for (const x of [136, 176]) {
      draw.rect(x, y - half - 1.8, 5.4, 2 * half + 3.6, { radius: 1.6, fill: "#0a0d0e", shadow: p.cast(1) });
      draw.rect(x + 0.6, y - half - 1.2, 4.2, 2 * half + 2.4, { radius: 1.2, fill: linear("#fbfcf9", "#a5afb2") });
    }
    p.lip(0, 0, width, height, { ends: 4 });
  }));
}

const axisOf = (i: number, count: number) => count > 4 ? "Item " + i : "XYZW"[i];

function axes(ports: readonly Port[]) {
  return ui.column(ports.map(({ name }) => ui.ports(ports.length > 2 ? ui.row([
    ui.number(name, { step: 1 }), ui.fixed(20, 24, instruments.crossKey(ui.remove(name), 20, 24)),
  ]) : ui.number(name, { step: 1 }), { input: name })));
}

export default node({
  name: "List",
  config: { kind: "List" },
  validate: { kind: choice(...kinds) },
  inputs: ({ config }) => ({ in: config.kind === "Vector" ? variadic(number(), 0, "One number of the vector.", { min: 2 })
    : variadic(any(), null, "One item of the list.") }),
  labels: ({ config }) => ({ title: config.kind, inputs: { in: config.kind === "Vector" ? axisOf : (i, count) => count > 1 ? "Item " + i : "Item" }, outputs: { value: config.kind } }),
  outputs({ shapes, names, connected, config }) {
    const count = shapes.in.length;
    const value = config.kind === "Vector" ? vector(count) : array(itemShape(shapes.in, names.in, connected), count);
    return { value: output(value, "All items as one list, from top to bottom.") };
  },
  execute({ inputs, config }) {
    return config.kind === "Vector" && inputs.in.includes(null) ? null : { value: withGaps(inputs.in) };
  },
  display({ ports, config }) {
    const wires = ports.in, add = instruments.addInput("in");
    const board = config.kind === "Vector" ? axes(wires) : wires.reduce<Part>((part, { name }, i) => ui.ports(part, { input: name, at: (i + 0.5) / wires.length }),
      loom(wires.map(({ value }) => value !== null)));
    return [ui.column([ui.ports(board, { output: "value" }), ui.select("kind", { options: kinds }), add], { gap: config.kind === "Vector" ? "section" : "normal" })];
  },

  description: "Join values of one type into a list",
  tags: ["array", "numbers", "vector", "colors", "texts", "combine", "join", "components", "combine xyz", "join geometry"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
  </svg>`,
  accent: "#ffc476",
});
