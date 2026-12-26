import { input, instruments, node, number, output, transform, transforms, ui, union, vector, setting } from "@gemma/core";
import { keysOf, vectors } from "@gemma/core/internal.ts";
import { squareRule } from "@gemma/graphics/board.ts";
import { finite } from "./placing.ts";
import { actions, sheet, type Pulls } from "./sheet.ts";
import { rail } from "./table.ts";

export default node({
  name: "Transform",
  description: "Move, turn and scale around a pivot",
  tags: ["move", "position", "translate", "rotate", "rotation", "2d", "scale", "pivot", "anchor", "turn", "null object", "spin"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 15V3m-2 2l2-2 2 2M3 15h12m-2-2l2 2-2 2M7.5 10.5l3.4-5 5 3.4"/>
  </svg>`,
  settings: { square: setting(number(), 100, "", { check: squareRule }) },
  inputs: {
    position: input(vector(2), [0, 0], "Where it goes, in pixels right of and above the middle."),
    rotation: input(number(), 0, "How far it is turned, in degrees."),
    scale: input(union(number(), vector(2)), [1, 1], "How large it is on each axis, where 1 is unchanged."),
    pivot: input(vector(2), [0, 0], "The point it turns and scales around."),
  },
  types: {} as { data: Pulls },
  outputs: {
    transform: output(transform(2), "Position, rotation and scale together."),
    position: output(vector(2), "Where the pivot ends up."),
  },
  execute({ position, rotation, scale, pivot }) {
    if (!position || rotation === null || scale === null || !pivot) return null;
    const result = { transform: transforms.from({ position, rotation, scale, pivot }), position: vectors.plus(position, pivot) };
    return finite(result.transform) ? result : null;
  },
  actions,
  display(context) {
    const { ports } = context, connected = keysOf(ports).filter(key => ports[key].connected);
    const table = sheet(context, { ...instruments.samples(context, ["position", "rotation", "scale", "pivot"]), connected, result: context.outputs.position });
    return [
      ui.row([rail(context, ["position", "rotation", "scale", "pivot"], 100, 32), table], { gap: "joined" }),
    ];
  },
});
