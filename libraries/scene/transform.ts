import { all, type Vector2, type Transform as TransformValue, type Range } from "@gemma/core";
import { column, field, plate, row } from "@gemma/ui";
import { placed } from "./placing.ts";
import { sheet } from "./sheet.ts";

const width = 110;
function pair(input: string, step = 1) {
  return column(
    field(input + ".0", { label: "X", step }).width(width),
    field(input + ".1", { label: "Y", step }).width(width),
  ).ports({ input });
}

type Row = {
  /** Where it goes, in pixels right of and above the middle. */
  position: Vector2 | null;
  /** How far it is turned, in degrees. */
  rotation: number | null;
  /** How large it is on each axis, where 1 is unchanged. */
  scale: number | Vector2 | null;
  /** The point it turns and scales around. */
  pivot: Vector2 | null;
};

type Result = {
  /** Position, rotation and scale together. */
  transform: TransformValue<2> | null;
  /** Where the pivot ends up. */
  position: Vector2 | null;
};

export default class Transform {
  static meta = {
    name: "Transform",
    description: "Move, turn and scale around a pivot",
    tags: ["move", "position", "translate", "rotate", "rotation", "2d", "scale", "pivot", "anchor", "turn", "null object", "spin"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3 15V3m-2 2l2-2 2 2M3 15h12m-2-2l2 2-2 2M7.5 10.5l3.4-5 5 3.4"/>
    </svg>`,
  };
  square: Range<0.000001> = 100;
  position: Vector2 = [0, 0];
  rotation = 0;
  scale: number | Vector2 = [1, 1];
  pivot: Vector2 = [0, 0];

  execute(given: readonly Row[]): Result[] {
    return given.map(row => placed<Vector2>(row) ?? { transform: null, position: null });
  }

  display(given: Row) {
    const { outputs, index } = all<Transform>();
    return plate(row(
      column(
        pair("position"), field("rotation", { unit: "°", step: 1 }).width(width).height(42),
        typeof given.scale === "number" ? field("scale", { step: 0.01 }).width(width).height(63) : pair("scale", 0.01),
        pair("pivot"),
      ),
      column(sheet(given, outputs[index] ?? {}, this.square, square => { this.square = square; }), field(">position").ports({ output: "position" })),
    ));
  }
}
