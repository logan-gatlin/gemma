import { array, choice, input, instruments, transform, transforms, ui, union, vector } from "@gemma/core";
import { depths } from "./placing.js";
import { project } from "./stage.js";
import { graduation, snap } from "./table.js";
import { scope, scopeWidth as width } from "./scope.js";

const kinds = ["Points", "Directions", "Normals"], ways = ["World", "Local"];
const many = value => Array.isArray(value?.[0]);

function lifted(shape, depth) {
  if (shape.union) return shape.union.flatMap(member => lifted(member, depth));
  if (shape.items === "number") {
    const lengths = depth === 3 ? [3] : typeof shape.length === "number" ? [shape.length] : [2, 3];
    return lengths.map(vector);
  }
  return lifted(shape.items, depth).map(item => array(item, shape.length));
}

function convert({ through, points, kind, to }) {
  if (!through || points === null) return { value: null };
  const by = to === "World" ? through : transforms.inverse(through);
  if (!by) return { value: null, fault: "A scale is 0" };
  const each = { Points: transforms.point, Directions: transforms.direction, Normals: transforms.normal }[kind];
  const value = many(points) ? points.map(p => each(by, p)) : points.length ? each(by, points) : [];
  return value.flat().every(Number.isFinite) ? { value } : { value: null, fault: "Too large" };
}

const operand = ({ points, through, wired }) => wired || !through || through.z ? points : points.slice(0, 2);

export default {
  name: "Apply Transform",
  description: "Carry points, directions or normals through a transform, or back",
  tags: ["transform", "point", "points", "direction", "normal", "vector", "attach", "attachment", "local", "world", "space", "inverse", "matrix"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
  </svg>`,
  inputs: {
    transform: union(transform(2), transform(3)),
    points: input(union(vector(2), vector(3), array(vector(2)), array(vector(3))), [0, 0, 0]),
  },
  config: { kind: "Points", to: "World" },
  validate: { kind: choice(...kinds), to: choice(...ways), points: value => value.length === 3 && value.every(Number.isFinite) },
  outputs({ shapes, connected }) {
    const through = connected.includes("transform") ? depths(shapes.transform) : [2];
    const members = through.flatMap(depth => connected.includes("points") ? lifted(shapes.points, depth) : [vector(depth)]);
    const unique = [...new Map(members.map(shape => [JSON.stringify(shape), shape])).values()];
    return { value: unique.length > 1 ? union(...unique) : unique[0] };
  },
  labels: { outputs: { value: "Result" } },
  execute({ inputs: { transform: through, points }, config: { kind, to }, connected }) {
    points = operand({ points, through, wired: connected.includes("points") });
    return { value: convert({ through, points, kind, to }).value };
  },
  actions: {
    move({ start, dx, dy, shift, data: { unit, solid } }) {
      if (!dx && !dy) return {};
      const [u, v] = solid ? project([1, 0, 0]) : [1, 0];
      const sy = solid ? project([0, 1, 0])[1] : -1;
      const x = dx * unit / u, y = (dy * unit - x * v) / sy;
      const step = shift ? unit / 24 : unit / 480;
      return { points: [x ? snap(start.points[0] + x, step) : start.points[0], y ? snap(start.points[1] + y, step) : start.points[1], start.points[2]] };
    },
  },
  display(context) {
    const { config, ports } = context;
    const { kind, to } = config, through = ports.transform.value, wired = ports.points.connected;
    const points = operand({ points: ports.points.value, through, wired }), listed = many(points);
    const { value, fault } = convert({ through, points, kind, to });
    const list = listed ? points : points?.length ? [points] : [], results = listed ? value ?? [] : value ? [value] : [];
    const solid = ports.transform.connected && depths(ports.transform.shape).includes(3) || wired && list[0]?.length === 3;
    const screen = scope({
      frames: [], solid, kind, editable: !wired, before: list.slice(0, 128), after: results.slice(0, 128),
      result: results[0], count: solid ? 3 : 2, label: to, fault,
    });
    const axes = solid ? [0, 1, 2] : [0, 1];
    const input = listed || (wired && !points?.length)
      ? count(points ? points.length + " " + (points.length === 1 ? kind.slice(0, -1) : kind).toLowerCase() : "—")
      : ui.row(axes.map(i => graduation(context, "points", i, width / axes.length, 32)), { gap: "joined" });
    return [
      ui.column([
        ui.ports(input, { input: "points" }),
        ui.ports(ui.ports(screen.face, { input: "transform", at: screen.at(75) }), { output: "value", at: screen.window }),
      ], { gap: "joined" }),
      instruments.bank("kind", kinds),
      instruments.bank("to", ways, { labels: ["To world", "To local"] }),
    ];
  },
};

function count(text) {
  return instruments.plate(32, p => {
    p.well(0, 0, p.width, 32);
    p.text(p.width - 11, 20, text, instruments.mint, 13, "end");
    p.input(16);
  }, width);
}
