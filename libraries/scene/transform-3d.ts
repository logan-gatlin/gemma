import type { Vector3, Transform, Range } from "@gemma/core";
import { placed } from "./placing.ts";
import { column, field, plate, row } from "@gemma/ui";
import { stage } from "./stage.ts";

function stack(input: string, unit = "") {
  return column(...["X", "Y", "Z"].map((label, i) => field(input + "." + i, { label, step: 1, unit }).size(110, 32))).ports({ input });
}

type Row = {
  /** Where it goes. */
  position: Vector3;
  /** How far it is turned around each axis, in degrees. */
  rotation: Vector3;
  /** How large it is on each axis, where 1 is unchanged. */
  scale: number | Vector3;
  /** The point it turns and scales around. */
  pivot: Vector3;
};

type Result = {
  /** Position, rotation and scale together. */
  transform: Transform<3>;
  /** Where the pivot ends up. */
  position: Vector3;
};

export default class Transform3D {
  static meta = {
    name: "Transform 3D",
    description: "Move, turn and scale around a pivot in 3D",
    tags: ["3d", "position", "move", "translate", "rotate", "rotation", "euler", "scale", "pivot", "anchor", "null object", "turn", "drag to rotate", "spin", "trackball", "orbit"],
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

  execute(row: Row): Result {
    return placed<Vector3>(row);
  }

  display(given: Partial<Row>, result?: Result) {
    return plate(
      row(column(stack("position"), stack("rotation", "°")), stage(given, result ?? {}, this.square, square => { this.square = square; })),
      field("scale", { step: 0.01 }), field("pivot", { step: 1 }), field(">position").ports({ output: "position" }),
    );
  }
}
