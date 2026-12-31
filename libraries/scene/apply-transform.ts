import { transforms, type Kind, type Handler, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { plugged, spaces, typeOf, vectors } from "@gemma/core/internal.ts";
import { field, plate, readout, row, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { carried, type Carried } from "./carried.ts";
import type { Place } from "./places.ts";
import { depths } from "./placing.ts";
import { positionOf } from "@gemma/motion/elements.ts";
import { scope, shifted, type Point } from "./scope.ts";

const carry: Readonly<Record<ApplyTransform["kind"], (by: Transform, point: Point) => Point>> = { Point: spaces.point, Direction: spaces.direction, Normal: spaces.normal };

function arrow(p: Pen, from: Vector2, end: Vector2, stroke: string, normal: boolean) {
  const way = vectors.unit(vectors.minus(end, from));
  if (!way) return;
  const side: Vector2 = [-way[1], way[0]], look = { stroke, width: 2 };
  p.path([from, end], look);
  const base = vectors.plus(end, way, -6);
  p.path([vectors.plus(base, side, 3), end, vectors.plus(base, side, -3)], look);
  if (!normal) return;
  p.path([vectors.plus(from, side, 21), vectors.plus(from, side, -21)], look);
  p.path([vectors.plus(from, way, 6), vectors.plus(vectors.plus(from, way, 6), side, 6), vectors.plus(from, side, 6)], { ...look, width: 1 });
}

type Row<T = Transform, P = Point | Place> = {
  /** The move to carry it through. */
  transform: T;
  /** The point, place, direction or normal to carry. */
  point: P;
};

type Result<T, P> = {
  /** The point, place, direction or normal in world or local coordinates. */
  result: P extends Place ? Carried : T extends Transform<2> ? P : Vector3;
};

export default class ApplyTransform<T extends Transform = Transform, P extends Point | Place = Vector2> {
  static meta = {
    name: "Apply Transform",
    description: "Carry a point, a place, a direction or a normal through a transform, or back",
    tags: ["places", "points", "scan", "mirror", "move", "turn", "direction", "transform", "point", "normal", "matrix", "vector", "attach", "attachment", "local", "world", "space", "inverse"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
    </svg>`,
  };
  point: Point = [0, 0];
  kind: "Point" | "Direction" | "Normal" = "Point";
  to: "To world" | "To local" = "To world";

  execute({ transform, point }: Row<T, P>): Result<T, P> {
    const by = this.to === "To world" ? transform : transforms.inverse(transform);
    if (!by) throw "A transform with zero scale has no inverse";
    if ("position" in point) return { result: carried(point, by) } as Result<T, P>;
    const result = carry[this.kind](by, point);
    if (!result.every(Number.isFinite)) throw "The result is too large";
    return { result } as Result<T, P>;
  }

  display({ point: own, transform: through }: Partial<Row>, result?: Result<Transform, Point | Place>) {
    const { kind, to } = this;
    const wired = plugged("point"), shape = typeOf<Kind>("transform"), place = own && "position" in own;
    const point = place ? positionOf(own) : own ?? null;
    const value = result?.result, after = value && "position" in value ? value.position : value ?? null;
    const solid = (through ? !!through.z : !!shape && depths(shape).includes(3)) || point?.length === 3;
    const vector = !place && kind !== "Point";
    const board = scope(solid, [point, after].filter(at => at !== null), wired ? 0.1 : vector ? 0.5 : 50, (p, at, unit) => {
      if (!point) return;
      const zero = at([0, 0]), start = at(point), end = after && at(after);
      if (vector) {
        arrow(p, zero, start, "hand", kind === "Normal");
        if (end) arrow(p, zero, end, "cable", kind === "Normal");
      } else if (end) p.path([start, end], { stroke: "#89bcb4", width: 1.6 });
      if (end && (!vector || !Math.hypot(...vectors.minus(end, zero)))) {
        const same = Math.hypot(...vectors.minus(end, start)) < 8;
        p.circle(...end, same ? 9 : 4, same ? { stroke: "cable", width: 1.6 } : { fill: "cable" });
      }
      const onDrag: Handler = by => ({ point: by.dx || by.dy ? shifted(point, by, unit, solid) : point });
      handle(p, start, { dot: "hand", onDrag: wired ? { point } : onDrag });
    });
    const step = vector ? 0.01 : 1, folded = through && to === "To local" && !transforms.inverse(through);
    const input = place ? readout(point, { color: "cable" }).width(288)
      : row(...["X", "Y", "Z"].slice(0, solid ? 3 : 2).map((label, i) => field("point." + i, { label, step }).width(solid ? 91 : 140)));
    return plate(
      input.ports({ input: "point" }), board.ports({ input: "transform" }),
      folded ? readout("× 0").ports({ output: "result" }) : place ? readout(after, { color: "cable" }).ports({ output: "result" }) : field(">result"),
      !place && field("kind", { label: "" }), field("to", { label: "" }),
    );
  }
}
