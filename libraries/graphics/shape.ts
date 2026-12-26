import { choice, gp, input, instruments, node, number, output, ui, vector, type Hand, type Vector2, setting } from "@gemma/core";
import { filled, keysOf } from "@gemma/core/internal.ts";
import { board, clip, fitted, kept, limits, outline, pin, pitch, slid, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { ellipse, line, maxSides, polygon, rectangle } from "./outlines.ts";
import { path } from "./knots.ts";

const shapes = {
  Line: line, Rectangle: rectangle, Ellipse: ellipse, Polygon: polygon,
};
const names = keysOf(shapes), keys = ["position", "width", "height", "cornerRadius", "sides"] as const, accent = "#6db8ff";
const size = { width: 212, height: 110 };

type Given = Parameters<typeof polygon>[0];
type Dragged = Pick<Hand, "dx" | "dy" | "moved"> & {
  readonly start: { readonly position: Vector2 | null; readonly width: number | null; readonly height: number | null }; readonly connected: readonly string[]; readonly data: { readonly square: number };
};
function draw(shape: keyof typeof shapes, { position = [0, 0], width = 0, height = 0, cornerRadius = 0, sides = 3 }: { readonly [K in keyof Given]?: Given[K] | null }) {
  const values = { position, width, height, cornerRadius, sides };
  return filled(values) ? shapes[shape](values) : null;
}

const pull = (side: 1 | -1) => ({ start, connected, dx, dy, moved, data: { square } }: Dragged) => {
  if (!dx && !dy || !start.position) return {};
  const tidy = (n: number) => Number(n.toFixed(6)) || 0, old = start.position, position: [number, number] = [...old], ways = [dx, -dy], most = limits(size, square);
  const sides: { width?: number; height?: number } = {};
  (["width", "height"] as const).forEach((key, axis) => {
    const long = start[key];
    if (long === null || connected.includes(key)) return;
    const middle = old[axis], half = side * long / 2;
    const end = moved(middle + half, ways[axis], square / pitch, kept(middle + half, most[axis]));
    const other = connected.includes("position") ? 2 * middle - end : middle - half;
    position[axis] = tidy((end + other) / 2);
    sides[key] = tidy(side * (end - other));
  });
  return { position, ...sides };
};

export default node({
  name: "Shape",
  description: "A line, rectangle, ellipse or polygon as a path",
  tags: ["line", "path", "rectangle", "square", "ellipse", "circle", "oval", "polygon", "triangle", "outline", "hexagon", "vector", "pentagon", "rounded corners"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linejoin="round">
    <circle cx="6.4" cy="6.4" r="4.6" stroke="#6db8ff"/><path d="M7.5 9.5H16V16H7.5Z" stroke="#ffd27a"/>
  </svg>`,
  types: {} as { data: { move: Dragged["data"]; resize: Dragged["data"]; first: Dragged["data"]; last: Dragged["data"] } },
  settings: { shape: setting(choice(...names), "Rectangle"), square: setting(number(), null, "", { check: squareRule }) },
  inputs: ({ shape }) => ({
    position: input(vector(2, { step: 10 }), [0, 0], "Where the middle lies, in pixels right of and above the middle of the picture."),
    width: input(number({ step: 10 }), 400, "How wide the shape is."),
    height: input(number({ step: 10 }), 300, "How high the shape is."),
    ...["Rectangle", "Polygon"].includes(shape) && { cornerRadius: input(number({ min: 0, step: 5 }), 0, "How round the corners are.") },
    ...shape === "Polygon" && { sides: input(number({ min: 3, max: maxSides, step: 1 }), 6, "How many sides the polygon has.") },
  }),
  outputs: { path: output(path(), "The outline of the shape.") },
  execute(given) {
    const { shape } = given;
    const path = draw(shape, given);
    return path && { path };
  },
  actions: {
    move: event => slid(size)(event),
    resize({ start: { width, height }, dx, dy, moved, data: { square } }) {
      if (width === null || height === null || !dx && !dy) return {};
      const unit = 2 * square / pitch;
      return { width: moved(width, dx, unit, { min: 0 }), height: moved(height, dy, unit, { min: 0 }) };
    },
    first: event => pull(-1)(event),
    last: event => pull(1)(event),
  },
  display(context) {
    const { config, ports } = context, { shape } = config, locked = (key: typeof keys[number]) => !!ports[key].connected;
    const values = instruments.samples(context, keys);
    const path = context.outputs.path ?? draw(shape, values), sheet = { ...size, ...fitted(context, path && boxOf(path), size) }, at = view(sheet);
    const pins: { readonly at: Vector2; readonly action: string; readonly locked: boolean; readonly cross?: boolean }[] = [], rim: Vector2[] = [];
    if (path && filled(values)) {
      const [x, y] = values.position, w = values.width / 2, h = values.height / 2;
      const sized = locked("width") && locked("height");
      if (shape === "Line") pins.push({ at: [x - w, y - h], action: "first", locked: sized }, { at: [x + w, y + h], action: "last", locked: sized });
      else pins.push({ at: [x + Math.abs(w), y - Math.abs(h)], action: "resize", locked: sized });
      pins.push({ at: [x, y], action: "move", locked: locked("position"), cross: true });
      if (shape === "Ellipse" || shape === "Polygon") for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) rim.push(at.at([x + a * Math.abs(w), y + b * Math.abs(h)]));
    }
    const shown = pins.map(({ at: place, ...pin }) => ({ ...pin, at: at.at(place) }))
      .filter(({ at: [x, y] }) => x > -6 && x < size.width + 6 && y > -6 && y < size.height + 6);
    const face = board({ ...sheet, note: !path && "—" }, p => {
      outline(p, path, at, size, accent);
      if (rim.length) for (const box of clip(rim, size, true)) p.path(gp.trail(box, true), "#5d6a6e70", 0.8);
      for (const { at, ...options } of shown) pin(p, at, options);
    }, shown.map(({ at, action, locked }) => instruments.grip(at, !locked && action, { square: sheet.square })));
    return [
      ui.ports(face, { output: "path" }),
      ui.select("shape"),
      ui.column([
        ui.vector("position", ["X", "Y"]),
        ui.number("width", { ...shape !== "Line" && { min: 0 } }),
        ui.number("height", { ...shape !== "Line" && { min: 0 } }),
        ui.number("cornerRadius"),
        ui.number("sides"),
      ]),
    ];
  },
});
