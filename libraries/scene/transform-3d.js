import { choice, components, input, instruments, number, role, transform, ui, union, vector } from "@gemma/core";
import { missing, place, placed, finite } from "./placing.js";
import { actions, stage } from "./stage.js";
import { graduation, rail, reference, sizes } from "./table.js";



export default {
  name: "Transform 3D",
  description: "Move, turn and scale around a pivot in 3D, on its own or on a parent",
  tags: ["3d", "position", "translate", "move", "rotate", "rotation", "euler", "scale", "pivot", "anchor", "parent", "child", "attach", "space"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 10V2M7 4l2-2 2 2M9 10l-6.5 4M9 10l6.5 4M2.5 11.4V14h2.600M15.5 11.4V14h-2.600"/>
  </svg>`,
  inputs: {
    parent: role("optional", union(transform(2), transform(3))),
    position: input(components("x", "y", "z"), [0, 0, 0]),
    rotation: input(components("x", "y", "z"), [0, 0, 0]),
    scale: input(union(number(), vector(3)), [1, 1, 1]),
    pivot: input(vector(3), [0, 0, 0]),
  },
  config: { space: "Local", square: 1 },
  validate: { space: choice("Local", "World"), square: n => sizes.includes(n), scale: Array.isArray },
  outputs: placed(3),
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
    const board = stage({
      position: ports.position.value, rotation: ports.rotation.value, scale: read("scale"), pivot: read("pivot"),
      space: config.space, square: config.square, connected, parent: ports.parent.value, result: context.output("position"),
    });
    const strip = (key, name) => {
      const head = instruments.face(100, 32, p => {
        p.draw.rect(0, 0, 100, 32, { fill: "#c1cbcb" });
        p.text(10, 20, name, instruments.ink, 12, "start");
        p.screw(88, 16, 3.5);
      });
      return ui.ports(ui.row([ui.fixed(100, 32, head), ...[0, 1, 2].map(i => graduation(context, key, i, 90, 32))],
        { gap: "joined" }), { input: key });
    };
    return [
      ui.column([
        ui.row([rail(context, ["position", "rotation"], 100, 32), board], { gap: "joined" }),
        strip("scale", "Scale"), strip("pivot", "Pivot"),
      ], { gap: "joined" }),
      reference(context),
    ];
  },
};
