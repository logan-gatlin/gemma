import { choice, input, node, output, transform, transforms, ui, union, vector, type Kind, type Transform } from "@gemma/core";
import { depths } from "./placing.ts";
import { project } from "./stage.ts";
import { scope, type Point } from "./scope.ts";

const kinds = ["Point", "Direction", "Normal"] as const, ways = ["To world", "To local"] as const;
interface Asked { readonly through: Transform | null; readonly point: Point | null }

const lengths = (shape: Kind): (2 | 3)[] => shape.union ? shape.union.flatMap(lengths) : [shape.length === 2 ? 2 : 3];

const carry: Readonly<Record<(typeof kinds)[number], (by: Transform, point: Point) => Point>> = { Point: transforms.point, Direction: transforms.direction, Normal: transforms.normal };

function convert({ through, point, kind, to }: Asked & { readonly kind: (typeof kinds)[number]; readonly to: string }) {
  if (!through || point === null) return null;
  const by = to === ways[0] ? through : transforms.inverse(through);
  if (!by) return null;
  const value = carry[kind](by, point);
  if (!value.every(Number.isFinite)) throw "The result is too large";
  return value;
}

const operand = ({ point, through, wired }: Asked & { readonly wired: boolean }): Point | null => wired || !through || through.z || !point ? point : [point[0], point[1]];

export default node({
  name: "Apply Transform",
  description: "Carry a point, a direction or a normal through a transform, or back",
  tags: ["direction", "transform", "point", "normal", "matrix", "vector", "attach", "attachment", "local", "world", "space", "inverse"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
  </svg>`,
  inputs: {
    transform: input(union(transform(2), transform(3)), null, "The move to carry it through."),
    point: input(union(vector(2), vector(3)), [0, 0, 0], "The point, direction or normal to carry."),
  },
  types: {} as { data: { move: { unit: number; solid: boolean } } },
  config: { kind: "Point", to: "To world" },
  validate: { kind: choice(...kinds), to: choice(...ways), point: vector(3) },
  outputs({ shapes, connected }) {
    const unique = [...new Set(depths(shapes.transform).flatMap(depth => depth === 3 || !connected.includes("point") ? depth : lengths(shapes.point)))];
    return { result: output(unique.length > 1 ? union(...unique.map(n => vector(n))) : vector(unique[0]), "What it becomes.") };
  },
  execute({ inputs: { transform: through, point: given }, config: { kind, to }, connected }) {
    const point = operand({ point: given, through, wired: connected.includes("point") });
    return { result: convert({ through, point, kind, to }) };
  },
  actions: {
    move({ start: { point }, dx, dy, moved, data: { unit, solid } }) {
      if (!point) return {};
      const [u, v] = solid ? project([1, 0, 0]) : [1, 0], sy = solid ? project([0, 1, 0])[1] : -1, across = dx / u;
      return { point: [moved(point[0], across, unit), moved(point[1], (dy - across * v) / sy, unit), point[2] ?? 0] };
    },
  },
  display(context) {
    const { config, ports, error } = context;
    const { kind, to } = config, through = ports.transform.value, wired = ports.point.connected;
    const point = operand({ point: ports.point.value, through, wired }), value = context.outputs.result;
    const solid = ports.transform.connected && depths(ports.transform.shape).includes(3) || wired && point?.length === 3;
    const results = context.allOutputs.result, flat = to === ways[1] && !!through && !transforms.inverse(through);
    const others = ports.point.all.map((point, i) => i === context.item ? null : [operand({ point, through, wired }), results[i]] as const)
      .filter(pair => !!pair?.[0] && !!pair[1]).slice(0, 128) as (readonly [Point, Point])[];
    const screen = scope({
      frames: [], solid, kind, editable: !wired, faint: others.length,
      before: [...others.map(([before]) => before), ...point ? [point] : []], after: [...others.map(([, after]) => after), ...value ? [value] : []],
      result: value ?? undefined, count: solid ? 3 : 2, fault: error, note: flat ? "The scale is 0" : null,
    });
    return [
      ui.column([
        ui.vector("point", solid ? ["X", "Y", "Z"] : ["X", "Y"], { step: kind === "Point" ? 1 : 0.01 }),
        ui.ports(ui.ports(screen.face, { input: "transform", at: screen.at(75) }), { output: "result", at: screen.window }),
      ], { gap: "joined" }),
      ui.select("kind", { options: kinds }),
      ui.select("to", { options: ways }),
    ];
  },
});
