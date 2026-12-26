import { choice, gp, input, instruments, number, output, ui, vector } from "@gemma/core";
import { board, clip, fitted, kept, limits, outline, pin, pitch, slid, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { ellipse, line, maxSides, polygon, rectangle } from "./outlines.ts";
import { path } from "./knots.ts";

const shapes = {
  Line: line, Rectangle: rectangle, Ellipse: ellipse, Polygon: polygon,
};
const names = Object.keys(shapes), accent = "#6db8ff";
const size = { width: 212, height: 110 };

function draw(shape, values) {
  return Object.values(values).includes(null) ? null : shapes[shape](values);
}

const pull = side => ({ start, connected, dx, dy, moved, data: { square } }) => {
  if (!dx && !dy || !start.position) return {};
  const tidy = n => Number(n.toFixed(6)) || 0, position = [...start.position], sides = {}, ways = [dx, -dy], most = limits(size, square);
  ["width", "height"].forEach((key, axis) => {
    if (connected.includes(key)) return;
    const middle = start.position[axis], half = side * start[key] / 2;
    const end = moved(middle + half, ways[axis], square / pitch, kept(middle + half, most[axis]));
    const other = connected.includes("position") ? 2 * middle - end : middle - half;
    position[axis] = tidy((end + other) / 2);
    sides[key] = tidy(side * (end - other));
  });
  return { position, ...sides, square };
};

export default {
  name: "Shape",
  description: "A line, rectangle, ellipse or polygon as a path",
  tags: ["line", "path", "rectangle", "square", "ellipse", "circle", "oval", "polygon", "triangle", "outline", "hexagon", "vector", "pentagon", "rounded corners"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linejoin="round">
    <circle cx="6.4" cy="6.4" r="4.6" stroke="#6db8ff"/><path d="M7.5 9.5H16V16H7.5Z" stroke="#ffd27a"/>
  </svg>`,
  inputs: {
    position: input(vector(2), [0, 0], "Where the middle lies."),
    width: input(number(), 400, "How wide the shape is."),
    height: input(number(), 300, "How high the shape is."),
    cornerRadius: input(number(), 0, "How round the corners are."),
    sides: input(number(), 6, "How many sides the polygon has."),
  },
  when: { cornerRadius: ({ config }) => ["Rectangle", "Polygon"].includes(config.shape), sides: ({ config }) => config.shape === "Polygon" },
  outputs: { path: output(path(), "The outline of the shape.") },
  config: { shape: "Rectangle", square: 100 },
  view: ["square"],
  validate: { shape: choice(...names), square: squareRule },
  execute({ inputs, config: { shape } }) {
    const path = draw(shape, inputs);
    return path && { path };
  },
  actions: {
    move: slid(size),
    resize({ start: { width, height }, dx, dy, moved, data: { square } }) {
      if (!dx && !dy) return {};
      const [across, down] = [[width, dx], [height, dy]].map(([from, way]) => moved(from, way, 2 * square / pitch, { min: 0 }));
      return { width: across, height: down, square };
    },
    first: pull(-1),
    last: pull(1),
  },
  display(context) {
    const { config, ports } = context, { shape } = config, locked = key => ports[key].connected;
    const values = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key)]));
    const path = context.outputs.path ?? draw(shape, values), sheet = { ...size, ...fitted(config, path && boxOf(path), size) }, at = view(sheet);
    const pins = [];
    if (path) {
      const [x, y] = values.position, w = values.width / 2, h = values.height / 2;
      const sized = locked("width") && locked("height");
      if (shape === "Line") pins.push({ at: [x - w, y - h], action: "first", locked: sized }, { at: [x + w, y + h], action: "last", locked: sized });
      else pins.push({ at: [x + Math.abs(w), y - Math.abs(h)], action: "resize", locked: sized });
      pins.push({ at: [x, y], action: "move", locked: locked("position"), cross: true });
    }
    const shown = pins.map(({ at: place, ...pin }) => ({ ...pin, at: at.at(place) }))
      .filter(({ at: [x, y] }) => x > -6 && x < size.width + 6 && y > -6 && y < size.height + 6);
    const face = board({ ...sheet, note: !path && "—" }, p => {
      outline(p, path, at, size, accent);
      if (shape === "Ellipse" || shape === "Polygon") {
        const [x, y] = values.position, w = Math.abs(values.width / 2), h = Math.abs(values.height / 2);
        for (const box of clip([[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]].map(at.at), size, true))
          p.path(gp.trail(box, true), "#5d6a6e70", 0.8);
      }
      for (const { at, ...options } of shown) pin(p, at, options);
    }, shown.map(({ at, action, locked }) => instruments.grip(at, !locked && action, { square: sheet.square })));
    return [
      ui.ports(face, { output: "path" }),
      ui.select("shape", { options: names }),
      ui.column([
        ui.vector("position", ["X", "Y"], { step: 10 }),
        ui.number("width", { step: 10, ...shape !== "Line" && { min: 0 } }),
        ui.number("height", { step: 10, ...shape !== "Line" && { min: 0 } }),
        ui.number("cornerRadius", { step: 5, min: 0 }),
        ui.number("sides", { format: "integer", min: 3, max: maxSides }),
      ]),
    ];
  },
};
