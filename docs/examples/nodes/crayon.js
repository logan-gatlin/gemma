import { color, gp, output, ui } from "@gemma/core";

const crayons = [
  [0.89, 0.34, 0.3], [0.96, 0.6, 0.25], [0.98, 0.82, 0.32], [0.45, 0.74, 0.4],
  [0.27, 0.66, 0.68], [0.29, 0.5, 0.86], [0.55, 0.42, 0.8], [0.35, 0.27, 0.22],
];

const box = fill => gp.div().rounded(5).bg(gp.hex(fill)).border(1, "#00000040");

function choice() {
  const keys = crayons.map((fill, i) => box(fill).absolute().size(36)
    .left(10 + (i % 4) * 44).top(10 + Math.floor(i / 4) * 44)
    .hover(look => look.border(2, "#ffffff")).onPress(ui.set("color", fill)));
  return ui.fixed(188, 100, gp.div().relative().sizeFull().children(keys));
}

export default {
  name: "Crayon",
  description: "Choose one of eight colors",
  accent: "#e2574c",
  config: { color: crayons[0] },
  validate: { color: color(3) },
  outputs: { color: output(color(3), "The chosen color.") },
  execute: ({ config }) => ({ color: config.color }),
  display({ config, open }) {
    const chosen = box(config.color).onPress(open("crayons", choice));
    return [ui.ports(ui.field(chosen), { output: "color" })];
  },
};
