import { input, instruments, number, transform, ui, union, vector } from "@gemma/core";
import { finite, place } from "./placing.js";
import { actions, sheet } from "./sheet.js";
import { rail, sizes } from "./table.js";

export default {
  name: "Transform",
  description: "Move, turn and scale around a pivot",
  tags: ["2d", "position", "translate", "move", "rotate", "rotation", "scale", "pivot", "anchor", "null object"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 15V3m-2 2l2-2 2 2M3 15h12m-2-2l2 2-2 2M7.5 10.5l3.4-5 5 3.4"/>
  </svg>`,
  inputs: {
    position: input(vector(2), [0, 0]),
    rotation: input(number(), 0),
    scale: input(union(number(), vector(2)), [1, 1]),
    pivot: input(vector(2), [0, 0]),
  },
  config: { square: 100 },
  view: ["square"],
  validate: { square: n => sizes.includes(n), scale: Array.isArray },
  outputs: { transform: transform(2), position: vector(2) },
  execute({ inputs }) {
    if (Object.values(inputs).includes(null)) return null;
    const result = place(inputs);
    return finite(result.transform) ? result : null;
  },
  actions,
  display(context) {
    const { config, ports } = context, connected = Object.keys(ports).filter(key => ports[key].connected);
    const read = key => instruments.sample(context, key);
    const table = sheet({
      position: read("position"), rotation: read("rotation"), scale: read("scale"), pivot: read("pivot"),
      square: config.square, connected, result: context.output("position"),
    });
    return [
      ui.row([rail(context, ["position", "rotation", "scale", "pivot"], 100, 32), table], { gap: "joined" }),
    ];
  },
};
