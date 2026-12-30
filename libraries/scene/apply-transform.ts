import { all, transforms, type Kind, type Handler, type Points, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { plugged, plural, spaces, typeOf, vectors } from "@gemma/core/internal.ts";
import { field, plate, readout, row, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { isColumn } from "@gemma/graphics/pass.ts";
import { carried } from "./carried.ts";
import { columnOf } from "./internal.ts";
import { plain, placesOf, withoutGaps, type Place, type Settled } from "./places.ts";
import { depths } from "./placing.ts";
import { picked } from "./posed.ts";
import { scope, shifted, type Point } from "./scope.ts";

interface Asked { readonly through: Transform | null; readonly point: Point | null }

const carry: Readonly<Record<ApplyTransform["kind"], (by: Transform, point: Point) => Point>> = { Point: spaces.point, Direction: spaces.direction, Normal: spaces.normal };

function convert({ through, point, kind, to }: Asked & { readonly kind: ApplyTransform["kind"]; readonly to: ApplyTransform["to"] }) {
  if (!through || point === null) return null;
  const by = to === "To world" ? through : transforms.inverse(through);
  if (!by) return null;
  const value = carry[kind](by, point);
  if (!value.every(Number.isFinite)) throw "The result is too large";
  return value;
}

const operand = ({ point, through, wired }: Asked & { readonly wired: boolean }): Point | null => wired || !through || through.z || !point ? point : [point[0], point[1]];

const across = 288, shown = 128;
const placed = (value: Row["point"] | Settled): value is Cloud | Settled => !!value && (!Array.isArray(value) || typeof value[0] !== "number");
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

type Cloud = Points<Place> | readonly (Place | null)[];
type Row<T = Transform, P = Point | Cloud> = {
  /** The move to carry it through. */
  transform: T | null;
  /** The point, places, direction or normal to carry. */
  point: P | null;
};

type Result<T, P> = {
  /** The point, places, direction or normal in world or local coordinates. */
  result: (P extends Cloud ? Settled : T extends Transform<2> ? P : Vector3) | null;
};

export default class ApplyTransform<T extends Transform = Transform, P extends Point | Cloud = Point | Cloud> {
  static meta = {
    name: "Apply Transform",
    description: "Carry a point, places, a direction or a normal through a transform, or back",
    tags: ["places", "points", "scan", "mirror", "move", "turn", "direction", "transform", "point", "normal", "matrix", "vector", "attach", "attachment", "local", "world", "space", "inverse"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
    </svg>`,
  };
  point: Point = [0, 0, 0];
  kind: "Point" | "Direction" | "Normal" = "Point";
  to: "To world" | "To local" = "To world";

  execute(rows: readonly Row<T, P>[]): Result<T, P>[] {
    const { kind, to } = this, wired = plugged("point");
    return rows.map(({ transform, point }) => {
      if (!placed(point)) return { result: convert({ through: transform, point: operand({ point, through: transform, wired }), kind, to }) };
      const by = transform && (to === "To world" ? transform : transforms.inverse(transform));
      return { result: by ? carried(plain(placesOf(point)), by) : null };
    }) as Result<T, P>[];
  }

  display({ point: own, transform: through }: Row) {
    const { kind, to } = this;
    const { inputs, outputs, index } = all<ApplyTransform>(), result = outputs[index]?.result ?? null;
    const many = placed(own), wired = plugged("point"), shape = typeOf<Kind>("transform"), given = many ? null : own, point = operand({ point: given, through, wired });
    const by = through && (to === "To world" ? through : transforms.inverse(through));
    const pairs: (readonly [Point, Point | null])[] = many && own ? seen(by, plain(placesOf(own))) : [];
    if (!many) for (let i = 0; i < inputs.length && pairs.length < shown; i++) {
      const before = inputs[i].point, after = outputs[i]?.result;
      if (i !== index && before && after && !placed(before) && !placed(after)) pairs.push([before, after]);
    }
    const solid = (through ? !!through.z : !!shape && depths(shape).includes(3)) || (many ? pairs.some(([at]) => at[2]) : wired && point?.length === 3), vector = !many && kind !== "Point", after = placed(result) ? null : result;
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
      const onDrag: Handler = by => ({ point: by.dx || by.dy ? shifted([point[0], point[1], point[2] ?? given?.[2] ?? 0], by, unit, solid) : given });
      handle(p, at(point), { dot: "hand", onDrag: wired ? { point } : onDrag });
    });
    const step = vector ? 0.01 : 1, folded = through && !by;
    const place = many ? readout(own && plural(withoutGaps(own).length, "place"), { color: "cable" }).width(across)
      : row(...["X", "Y", "Z"].slice(0, solid ? 3 : 2).map((label, i) => field("point." + i, { label, step }).width(solid ? 91 : 140)));
    board.ports({ input: "transform" });
    return plate(
      place.ports({ input: "point" }), many && !folded ? board.ports({ output: "result" }) : board,
      folded ? readout("× 0").ports({ output: "result" }) : !many && field(">result"), !many && field("kind", { label: "" }), field("to", { label: "" }),
    );
  }
}
