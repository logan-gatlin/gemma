import { choice, input, instruments, transform, transforms, ui, union, vector } from "@gemma/core";
import { depths } from "./placing.js";
import { project } from "./stage.js";
import { graduation, snap } from "./table.js";
import { scope, scopeWidth as width } from "./scope.js";

const kinds = ["Point", "Direction", "Normal"], ways = ["World", "Local"];

const lengths = shape => shape.union ? shape.union.flatMap(lengths) : [shape.length];

function convert({ through, point, kind, to }) {
  if (!through || point === null) return { value: null };
  const by = to === "World" ? through : transforms.inverse(through);
  if (!by) return { value: null, fault: "A scale is 0" };
  const value = { Point: transforms.point, Direction: transforms.direction, Normal: transforms.normal }[kind](by, point);
  return value.every(Number.isFinite) ? { value } : { value: null, fault: "Too large" };
}

const operand = ({ point, through, wired }) => wired || !through || through.z ? point : point.slice(0, 2);

export default {
  name: "Apply Transform",
  description: "Carry a point, a direction or a normal through a transform, or back",
  tags: ["transform", "point", "direction", "normal", "vector", "attach", "attachment", "local", "world", "space", "inverse", "matrix"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 16V9M2 16h7M5.5 12.5l8-8M9.3 4H14v4.7"/><circle cx="4.5" cy="4.5" r="1.2" fill="currentColor"/>
  </svg>`,
  inputs: {
    transform: union(transform(2), transform(3)),
    point: input(union(vector(2), vector(3)), [0, 0, 0]),
  },
  config: { kind: "Point", to: "World" },
  validate: { kind: choice(...kinds), to: choice(...ways), point: value => value.length === 3 && value.every(Number.isFinite) },
  outputs({ shapes, connected }) {
    const through = connected.includes("transform") ? depths(shapes.transform) : [2];
    const unique = [...new Set(through.flatMap(depth => depth === 3 || !connected.includes("point") ? depth : lengths(shapes.point)))];
    return { value: unique.length > 1 ? union(...unique.map(vector)) : vector(unique[0]) };
  },
  labels: { outputs: { value: "Result" } },
  all: ["point", "value"],
  execute({ inputs: { transform: through, point }, config: { kind, to }, connected }) {
    point = operand({ point, through, wired: connected.includes("point") });
    return { value: convert({ through, point, kind, to }).value };
  },
  actions: {
    move({ start, dx, dy, shift, data: { unit, solid } }) {
      if (!dx && !dy) return {};
      const [u, v] = solid ? project([1, 0, 0]) : [1, 0];
      const sy = solid ? project([0, 1, 0])[1] : -1;
      const x = dx * unit / u, y = (dy * unit - x * v) / sy;
      const step = shift ? unit / 24 : unit / 480;
      return { point: [x ? snap(start.point[0] + x, step) : start.point[0], y ? snap(start.point[1] + y, step) : start.point[1], start.point[2]] };
    },
  },
  display(context) {
    const { config, ports } = context;
    const { kind, to } = config, through = ports.transform.value, wired = ports.point.connected;
    const point = operand({ point: ports.point.value, through, wired });
    const { value, fault } = convert({ through, point, kind, to });
    const solid = ports.transform.connected && depths(ports.transform.shape).includes(3) || wired && point?.length === 3;
    const results = context.output.all("value");
    const others = ports.point.all.map((point, i) => i !== context.item && point && results[i] ? [operand({ point, through, wired }), results[i]] : null)
      .filter(Boolean).slice(0, 128);
    const screen = scope({
      frames: [], solid, kind, editable: !wired, faint: others.length,
      before: [...others.map(([before]) => before), ...point ? [point] : []], after: [...others.map(([, after]) => after), ...value ? [value] : []],
      result: value ?? undefined, count: solid ? 3 : 2, label: to, fault,
    });
    const axes = solid ? [0, 1, 2] : [0, 1];
    const input = ui.row(axes.map(i => graduation(context, "point", i, width / axes.length, 32)), { gap: "joined" });
    return [
      ui.column([
        ui.ports(input, { input: "point" }),
        ui.ports(ui.ports(screen.face, { input: "transform", at: screen.at(75) }), { output: "value", at: screen.window }),
      ], { gap: "joined" }),
      instruments.bank("kind", kinds, { width }),
      instruments.bank("to", ways, { labels: ["To world", "To local"] }),
    ];
  },
};
