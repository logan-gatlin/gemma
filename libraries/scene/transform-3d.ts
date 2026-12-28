import { input, number, output, transform, transforms, setting, union, vector } from "@gemma/core";
import { node, vectors } from "@gemma/core/internal.ts";
import { squareRule } from "@gemma/graphics/board.ts";
import { finite } from "./placing.ts";
import { column, field, plate, row } from "@gemma/ui";
import { stage } from "./stage.ts";

function stack(input: string, unit = "") {
  return column(...["X", "Y", "Z"].map((label, i) => field(input + "." + i, { label, step: 1, unit }).size(110, 32))).ports({ input });
}

export default node({
  whole: "each",
  name: "Transform 3D",
  description: "Move, turn and scale around a pivot in 3D",
  tags: ["3d", "position", "move", "translate", "rotate", "rotation", "euler", "scale", "pivot", "anchor", "null object", "turn"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 10V2M7 4l2-2 2 2M9 10l-6.5 4M9 10l6.5 4M2.5 11.4V14h2.600M15.5 11.4V14h-2.600"/>
  </svg>`,
  settings: { square: setting(number(), 100, "", { check: squareRule }) },
  inputs: {
    position: input(vector(3), [0, 0, 0], "Where it goes."),
    rotation: input(vector(3), [0, 0, 0], "How far it is turned around each axis, in degrees."),
    scale: input(union(number(), vector(3)), [1, 1, 1], "How large it is on each axis, where 1 is unchanged."),
    pivot: input(vector(3), [0, 0, 0], "The point it turns and scales around."),
  },
  outputs: {
    transform: output(transform(3), "Position, rotation and scale together."),
    position: output(vector(3), "Where the pivot ends up."),
  },
  execute({ position, rotation, scale, pivot }) {
    if (!position || rotation === null || scale === null || !pivot) return null;
    const result = { transform: transforms.from({ position, rotation, scale, pivot }), position: vectors.plus(position, pivot) };
    return finite(result.transform) ? result : null;
  },
  display(given, last) {
    return plate(
      row(column(stack("position"), stack("rotation", "°")), stage(given, last)),
      field("scale", { step: 0.01 }), field("pivot", { step: 1 }), field(">position").ports({ output: "position" }),
    );
  },
});
