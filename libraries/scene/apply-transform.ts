import { all, choice, input, node, output, transform, transforms, union, vector, type Kind, type Sets, type Transform, type Vector2, setting, typeOf } from "@gemma/core";
import { spaces, vectors } from "@gemma/core/internal.ts";
import { field, moved, plate, readout, row, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { depths } from "./placing.ts";
import { project } from "./stage.ts";
import { scope, type Point } from "./scope.ts";

const kinds = ["Point", "Direction", "Normal"] as const, ways = ["To world", "To local"] as const;
interface Asked { readonly through: Transform | null; readonly point: Point | null }

const lengths = (shape: Kind): (2 | 3)[] => shape.union ? shape.union.flatMap(lengths) : [shape.length === 2 ? 2 : 3];

const carry: Readonly<Record<(typeof kinds)[number], (by: Transform, point: Point) => Point>> = { Point: spaces.point, Direction: spaces.direction, Normal: spaces.normal };

function convert({ through, point, kind, to }: Asked & { readonly kind: (typeof kinds)[number]; readonly to: string }) {
  if (!through || point === null) return null;
  const by = to === ways[0] ? through : transforms.inverse(through);
  if (!by) return null;
  const value = carry[kind](by, point);
  if (!value.every(Number.isFinite)) throw "The result is too large";
  return value;
}

const operand = ({ point, through, wired }: Asked & { readonly wired: boolean }): Point | null => wired || !through || through.z || !point ? point : [point[0], point[1]];

const either = union(transform(2), transform(3));

function arrow(p: Pen, from: Vector2, end: Vector2, stroke: string, normal: boolean, faint: boolean) {
  const way = vectors.unit(vectors.minus(end, from));
  if (!way) return;
  const side: Vector2 = [-way[1], way[0]], look = { stroke, width: faint ? 1 : 2, opacity: faint ? 0.46 : 1 };
  p.path([from, end], look);
  const base = vectors.plus(end, way, -6);
  p.path([vectors.plus(base, side, 3), end, vectors.plus(base, side, -3)], look);
  if (!normal) return;
  p.path([vectors.plus(from, side, 21), vectors.plus(from, side, -21)], look);
  p.path([vectors.plus(from, way, 6), vectors.plus(vectors.plus(from, way, 6), side, 6), vectors.plus(from, side, 6)], { ...look, width: 1 });
}

export default node({
  name: "Apply Transform",
  description: "Carry a point, a direction or a normal through a transform, or back",
  tags: ["direction", "transform", "point", "normal", "matrix", "vector", "attach", "attachment", "local", "world", "space", "inverse"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
  </svg>`,
  settings: { kind: setting(choice(...kinds), "Point"), to: setting(choice(...ways), "To world") },
  inputs: {
    transform: input(either, null, "The move to carry it through."),
    point: input(union(vector(2), vector(3)), [0, 0, 0], "The point, direction or normal to carry."),
  },
  outputs() {
    const point = typeOf("point"), unique = [...new Set(depths(typeOf("transform") ?? either).flatMap(depth => depth === 3 || !point ? depth : lengths(point)))];
    return { result: output(unique.length > 1 ? union(...unique.map(n => vector(n))) : vector(unique[0]), "What it becomes.") };
  },
  execute({ transform: through, point: given, kind, to }) {
    const point = operand({ point: given, through, wired: !!typeOf("point") });
    return { result: convert({ through, point, kind, to }) };
  },
  display({ point: given, transform: through, kind, to }, { result }) {
    const wired = !!typeOf("point"), shape = typeOf("transform"), point = operand({ point: given, through, wired });
    const solid = !!shape && depths(shape).includes(3) || wired && point?.length === 3, vector = kind !== "Point";
    const [inputs, outputs] = all<{ point: Point[] }, { result: Point[] }>();
    const pairs: [Point, Point][] = [];
    if (Array.isArray(inputs.point) && Array.isArray(outputs.result)) inputs.point.forEach((v, i) => {
      if (pairs.length < 128 && i !== outputs.item && Array.isArray(v) && Array.isArray(outputs.result[i])) pairs.push([v, outputs.result[i]]);
    });
    const board = scope(solid, [...pairs.flat(), ...point ? [point] : [], ...result ? [result] : []], wired ? 0.1 : vector ? 0.5 : 50, (p, at, unit) => {
      const zero = at([0, 0]);
      const show = (a: Point, b: Point | null | undefined, faint: boolean) => {
        const before = at(a), after = b && at(b), opacity = faint ? 0.5 : 1;
        if (vector) {
          arrow(p, zero, before, "hand", kind === "Normal", faint);
          if (after) arrow(p, zero, after, "cable", kind === "Normal", faint);
        } else if (after) p.path([before, after], { stroke: "#89bcb4", width: faint ? 1 : 1.6, opacity });
        if (after && (!vector || !Math.hypot(...vectors.minus(after, zero)))) {
          const same = Math.hypot(...vectors.minus(after, before)) < 8;
          p.circle(...after, faint ? 2.5 : same ? 9 : 4, same && !faint ? { stroke: "cable", width: 1.6 } : { fill: "cable", opacity });
        }
        if (faint) p.circle(...before, 3, { stroke: "hand", width: 1.2, opacity });
      };
      pairs.forEach(([a, b]) => show(a, b, true));
      if (!point) return;
      show(point, result, false);
      const [u, v] = solid ? project([1, 0, 0]) : [1, 0], sy = solid ? project([0, 1, 0])[1] : -1;
      const onDrag: Sets = { point: ({ dx, dy }) => [
        moved(point[0], dx / u, unit), moved(point[1], (dy - dx / u * v) / sy, unit), point[2] ?? given?.[2] ?? 0,
      ] };
      handle(p, at(point), { dot: "hand", onDrag });
      p.circle(...at(point), 11, { onDrag, cursor: "grab" });
    });
    const step = vector ? 0.01 : 1;
    return plate(
      row(...["X", "Y", "Z"].slice(0, solid ? 3 : 2).map((label, i) => field("point." + i, { label, step }).width(solid ? 91 : 140))).ports({ input: "point" }),
      board.ports({ input: "transform" }),
      to === "To local" && through && !transforms.inverse(through) ? readout("× 0").ports({ output: "result" }) : field(">result", { label: "" }),
      field("kind", { label: "" }), field("to", { label: "" }),
    );
  },
});
