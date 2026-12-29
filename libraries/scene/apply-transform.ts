import { all, choice, input, output, transform, transforms, union, vector, type Kind, type Output, type Sets, type Transform, type Vector2, type Vector3, setting, typeOf } from "@gemma/core";
import { node, plural, spaces, vectors } from "@gemma/core/internal.ts";
import { field, plate, readout, row, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { isColumn } from "@gemma/graphics/pass.ts";
import { carried } from "./carried.ts";
import { columnOf } from "./internal.ts";
import { isPlaced, likeThese, plain, placesOf, placesShape, withoutGaps, type Places, type Settled } from "./places.ts";
import { depths } from "./placing.ts";
import { picked } from "./posed.ts";
import { scope, shifted, type Point } from "./scope.ts";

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

const either = union(transform(2), transform(3)), across = 288, shown = 128;
const placed = () => isPlaced(typeOf("point"));
const seen = (through: Transform | null, places: Settled) => {
  const position = columnOf(places, "position"), step = Math.max(1, places.length / shown);
  const flat = isColumn(position) ? picked(position, shown, 3) : Array.from({ length: Math.min(shown, places.length) }, (_, i) => Array.from(position.subarray(3 * Math.floor(i * step), 3 * Math.floor(i * step) + 3))).flat();
  return Array.from({ length: flat.length / 3 }, (_, i): readonly [Vector3, Vector3 | null] => {
    const at: Vector3 = [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
    return [at, through && spaces.point(through, at)];
  }).filter(([at]) => !Number.isNaN(at[0]));
};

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
  whole: "each",
  name: "Apply Transform",
  description: "Carry a point, places, a direction or a normal through a transform, or back",
  tags: ["places", "points", "scan", "mirror", "move", "turn", "direction", "transform", "point", "normal", "matrix", "vector", "attach", "attachment", "local", "world", "space", "inverse"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
  </svg>`,
  settings: { kind: setting(choice(...kinds), "Point"), to: setting(choice(...ways), "To world") },
  inputs: {
    transform: input(either, null, "The move to carry it through."),
    point: input(union(vector(2), vector(3), placesShape), [0, 0, 0], "The point, places, direction or normal to carry."),
  },
  outputs(): { readonly result: Output<Point | Settled> } {
    if (placed()) return { result: output(likeThese(typeOf("point")) as Kind<Settled>, "What it becomes.") };
    const point = typeOf<Kind>("point"), unique = [...new Set(depths(typeOf("transform") ?? either).flatMap(depth => depth === 3 || !point ? depth : lengths(point)))];
    return { result: output(unique.length > 1 ? union(...unique.map(n => vector(n))) : vector(unique[0]), "What it becomes.") };
  },
  execute({ transform: through, point: given, kind, to }) {
    if (!placed()) return { result: convert({ through, point: operand({ point: given as Point | null, through, wired: !!typeOf("point") }), kind, to }) };
    const by = through && (to === ways[0] ? through : transforms.inverse(through));
    if (!given) return { result: null };
    const places = plain(placesOf(given as Places));
    return { result: by && carried(places, by), pairs: () => seen(by, places) };
  },
  display({ point: own, transform: through, kind, to }, { result, pairs: some }) {
    const many = placed(), wired = !!typeOf("point"), shape = typeOf<Kind>("transform"), given = many ? null : own as Point | null, point = operand({ point: given, through, wired });
    const pairs: (readonly [Point, Point | null])[] = many ? some || [] : [];
    if (!many) {
      const [inputs, outputs] = all<{ point: Point[] }, { result: Point[] }>();
      if (Array.isArray(inputs.point) && Array.isArray(outputs.result)) inputs.point.forEach((v, i) => {
        if (pairs.length < shown && i !== outputs.item && Array.isArray(v) && Array.isArray(outputs.result[i])) pairs.push([v, outputs.result[i]]);
      });
    }
    const solid = !!shape && depths(shape).includes(3) || (many ? pairs.some(([at]) => at[2]) : wired && point?.length === 3), vector = !many && kind !== "Point", after = many ? null : result as Point | null;
    const board = scope(solid, [...pairs.flat(), point, after].filter(at => at !== null), wired ? 0.1 : vector ? 0.5 : 50, (p, at, unit) => {
      const zero = at([0, 0]);
      const show = (a: Point, b: Point | null | undefined, faint: boolean) => {
        const start = at(a), end = b && at(b), opacity = faint ? 0.5 : 1;
        if (vector) {
          arrow(p, zero, start, "hand", kind === "Normal", faint);
          if (end) arrow(p, zero, end, "cable", kind === "Normal", faint);
        } else if (end) p.path([start, end], { stroke: "#89bcb4", width: faint ? 1 : 1.6, opacity });
        if (end && (!vector || !Math.hypot(...vectors.minus(end, zero)))) {
          const same = Math.hypot(...vectors.minus(end, start)) < 8;
          p.circle(...end, faint ? 2.5 : same ? 9 : 4, same && !faint ? { stroke: "cable", width: 1.6 } : { fill: "cable", opacity });
        }
        if (faint) p.circle(...start, 3, { stroke: "hand", width: 1.2, opacity });
      };
      pairs.forEach(([a, b]) => show(a, b, true));
      if (!point) return;
      show(point, after, false);
      const onDrag: Sets = { point: by => by.dx || by.dy ? shifted([point[0], point[1], point[2] ?? given?.[2] ?? 0], by, unit, solid) : given };
      handle(p, at(point), { dot: "hand", onDrag });
    });
    const step = vector ? 0.01 : 1, folded = to === ways[1] && through && !transforms.inverse(through);
    const place = many ? readout(own && plural(withoutGaps(own as Places).length, "place"), { color: "cable" }).width(across)
      : row(...["X", "Y", "Z"].slice(0, solid ? 3 : 2).map((label, i) => field("point." + i, { label, step }).width(solid ? 91 : 140)));
    board.ports({ input: "transform" });
    return plate(
      place.ports({ input: "point" }), many && !folded ? board.ports({ output: "result" }) : board,
      folded ? readout("× 0").ports({ output: "result" }) : !many && field(">result"), !many && field("kind", { label: "" }), field("to", { label: "" }),
    );
  },
});
