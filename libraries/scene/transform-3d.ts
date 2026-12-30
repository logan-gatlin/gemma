import { all, type Vector3, type Transform, type Range } from "@gemma/core";
import { placed } from "./placing.ts";
import { column, field, plate, row } from "@gemma/ui";
import { stage } from "./stage.ts";

function stack(input: string, unit = "") {
  return column(...["X", "Y", "Z"].map((label, i) => field(input + "." + i, { label, step: 1, unit }).size(110, 32))).ports({ input });
}

type Row = {
  /** Where it goes. */
  position: Vector3 | null;
  /** How far it is turned around each axis, in degrees. */
  rotation: Vector3 | null;
  /** How large it is on each axis, where 1 is unchanged. */
  scale: number | Vector3 | null;
  /** The point it turns and scales around. */
  pivot: Vector3 | null;
};

type Result = {
  /** Position, rotation and scale together. */
  transform: Transform<3> | null;
  /** Where the pivot ends up. */
  position: Vector3 | null;
};

export default class Transform3D {
  static meta = {
    name: "Transform 3D",
    description: "Move, turn and scale around a pivot in 3D",
    tags: ["3d", "position", "move", "translate", "rotate", "rotation", "euler", "scale", "pivot", "anchor", "null object", "turn"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9 10V2M7 4l2-2 2 2M9 10l-6.5 4M9 10l6.5 4M2.5 11.4V14h2.600M15.5 11.4V14h-2.600"/>
    </svg>`,
  };
  square: Range<0.000001> = 100;
  position: Vector3 = [0, 0, 0];
  rotation: Vector3 = [0, 0, 0];
  scale: number | Vector3 = [1, 1, 1];
  pivot: Vector3 = [0, 0, 0];

  execute(given: readonly Row[]): Result[] {
    return given.map(row => placed<Vector3>(row) ?? { transform: null, position: null });
  }

  display(given: Row) {
    const { outputs, index } = all<Transform3D>();
    return plate(
      row(column(stack("position"), stack("rotation", "°")), stage(given, outputs[index] ?? {}, this.square, square => { this.square = square; })),
      field("scale", { step: 0.01 }), field("pivot", { step: 1 }), field(">position").ports({ output: "position" }),
    );
  }
}
