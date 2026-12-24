import { choice, input, instruments, number, role, transform, ui, union, vector } from "@gemma/core";
import { finite, missing, place, placed } from "./placing.js";
import { actions, sheet } from "./sheet.js";
import { rail, reference, sizes } from "./table.js";

export default {
  name: "Transform",
  description: "Move, turn and scale around a pivot, on its own or on a parent",
  tags: ["2d", "position", "translate", "move", "rotate", "rotation", "scale", "pivot", "anchor", "parent", "child", "attach", "space"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 15V3m-2 2l2-2 2 2M3 15h12m-2-2l2 2-2 2M7.5 10.5l3.4-5 5 3.4"/>
  </svg>`,
  inputs: {
    parent: role("optional", union(transform(2), transform(3))),
    position: input(vector(2), [0, 0]),
    rotation: input(number(), 0),
    scale: input(union(number(), vector(2)), [1, 1]),
    pivot: input(vector(2), [0, 0]),
  },
  config: { space: "Local", square: 1 },
  validate: { space: choice("Local", "World"), square: n => sizes.includes(n), scale: Array.isArray },
  outputs: placed(2),
  labels: { outputs: { transform: "World transform", position: "World position" } },
  execute({ inputs, config, connected }) {
    if (missing({ inputs, connected })) return null;
    const { parent, position, rotation, scale, pivot } = inputs;
    const result = place({ parent, position, rotation, scale, pivot, space: config.space });
    return finite(result.transform) ? result : null;
  },
  actions,
  display(context) {
    const { config, ports } = context, connected = Object.keys(ports).filter(key => ports[key].connected);
    const read = key => instruments.sample(context, key);
    const table = sheet({
      position: read("position"), rotation: read("rotation"), scale: read("scale"), pivot: read("pivot"),
      space: config.space, square: config.square, connected, parent: ports.parent.value,
      result: context.output("position"), count: context.output("position")?.length ?? 2,
    });
    return [
      ui.row([rail(context, ["position", "rotation", "scale", "pivot"], 100, 32), table], { gap: "joined" }),
      reference(context),
    ];
  },
};
