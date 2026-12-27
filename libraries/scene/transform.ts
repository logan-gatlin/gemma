import { input, node, number, output, setting, transform, transforms, union, vector } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { squareRule } from "@gemma/graphics/board.ts";
import { column, field, plate, row } from "@gemma/ui";
import { finite } from "./placing.ts";
import { sheet } from "./sheet.ts";

const width = 110;
function pair(input: string, step = 1) {
  return column(
    field(input + ".0", { label: "X", step }).width(width),
    field(input + ".1", { label: "Y", step }).width(width),
  ).ports({ input });
}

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
  outputs: {
    transform: output(transform(2), "Position, rotation and scale together."),
    position: output(vector(2), "Where the pivot ends up."),
  },
  execute({ position, rotation, scale, pivot }) {
    if (!position || rotation === null || scale === null || !pivot) return null;
    const result = { transform: transforms.from({ position, rotation, scale, pivot }), position: vectors.plus(position, pivot) };
    return finite(result.transform) ? result : null;
  },
  display(given, last) {
    return plate(row(
      column(
        pair("position"), field("rotation", { label: "", unit: "°", step: 1 }).width(width).height(42),
        typeof given.scale === "number" ? field("scale", { label: "", step: 0.01 }).width(width).height(63) : pair("scale", 0.01),
        pair("pivot"),
      ),
      column(sheet(given, last), field(">position", { label: "" }).ports({ output: "position" })),
    ));
  },
});
