import { choice, gp, input, node, number, output, vector, type Sets, type Vector2, setting, typeOf } from "@gemma/core";
import { dense, filled, keysOf } from "@gemma/core/internal.ts";
import { field, moved, plate } from "@gemma/ui";
import { clip, fitBoard, handle, kept, limits, outline, pitch, plot, slide, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { ellipse, line, maxSides, polygon, rectangle } from "./outlines.ts";
import { path } from "./knots.ts";

const shapes = {
  Line: line, Rectangle: rectangle, Ellipse: ellipse, Polygon: polygon,
};
const names = keysOf(shapes), accent = "#6db8ff";
const size = { width: 212, height: 110 };

type Given = Parameters<typeof polygon>[0];
function draw(shape: keyof typeof shapes, { position = [0, 0], width = 0, height = 0, cornerRadius = 0, sides = 3 }: { readonly [K in keyof Given]?: Given[K] | null }) {
  const values = { position, width, height, cornerRadius, sides };
  return filled(values) ? shapes[shape](values) : null;
}

function endpoint(side: number, position: Vector2, width: number, height: number, square: number): Sets {
  const most = limits(size, square), fixed = typeOf("position"), locked = [typeOf("width"), typeOf("height")];
  const shift = (axis: 0 | 1, way: number) => {
    const end = position[axis] + side * (axis ? height : width) / 2;
    return locked[axis] ? 0 : moved(end, way, square / pitch, kept(end, most[axis])) - end;
  };
  const tidy = (n: number) => Number(n.toFixed(6));
  return {
    ...!fixed && !locked.every(Boolean) && { position: ({ dx, dy }) =>
      [tidy(position[0] + shift(0, dx) / 2), tidy(position[1] + shift(1, -dy) / 2)] },
    width: ({ dx }) => dx ? tidy(width + side * shift(0, dx) * (fixed ? 2 : 1)) : undefined,
    height: ({ dy }) => dy ? tidy(height + side * shift(1, -dy) * (fixed ? 2 : 1)) : undefined,
  };
}

export default node({
  name: "Shape",
  description: "A line, rectangle, ellipse or polygon as a path",
  tags: ["line", "path", "rectangle", "square", "ellipse", "circle", "oval", "polygon", "triangle", "outline", "hexagon", "vector", "pentagon", "rounded corners"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linejoin="round">
    <circle cx="6.4" cy="6.4" r="4.6" stroke="#6db8ff"/><path d="M7.5 9.5H16V16H7.5Z" stroke="#ffd27a"/>
  </svg>`,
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
  display({ shape, square, position, width, height }, last) {
    const path = dense(last.path ?? null), sheet = fitBoard(size, path && boxOf(path), square), at = view(sheet), line = shape === "Line";
    const frame = plot({ ...sheet, lines(p) {
      outline(p, path, at, size, accent);
      if (!position || width === null || height === null || line || shape === "Rectangle") return;
      const rim = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => at.at([position[0] + a * width / 2, position[1] + b * height / 2]));
      for (const box of clip(rim, size, true)) p.draw.path(gp.trail(box, true), { stroke: "#5d6a6e70", strokeWidth: 0.8 });
    } }, p => {
      if (!path || !position || width === null || height === null) return void p.show(null, 0, 0, size.width, size.height);
      const [x, y] = position, unit = 2 * sheet.square / pitch;
      const pin = (point: Vector2, onDrag: Sets, cross = false) => {
        const [u, v] = at.at(point);
        if (u < -6 || u > size.width + 6 || v < -6 || v > size.height + 6) return;
        handle(p, [u, v], { cross, onDrag });
        p.circle(u, v, 11, { onDrag, cursor: "grab" });
      };
      if (line) for (const side of [-1, 1]) pin([x + side * width / 2, y + side * height / 2], endpoint(side, position, width, height, sheet.square));
      else pin([x + Math.abs(width) / 2, y - Math.abs(height) / 2], {
        width: ({ dx }) => moved(width, dx, unit, { min: 0 }),
        height: ({ dy }) => moved(height, dy, unit, { min: 0 }),
      });
      pin(position, slide(position, sheet), true);
    });
    const bounds = line ? {} : { min: 0 };
    return plate(
      frame.ports({ output: "path" }), field("shape", { label: "" }), field("position"),
      field("width", bounds), field("height", bounds),
      (shape === "Rectangle" || shape === "Polygon") && field("cornerRadius"), shape === "Polygon" && field("sides"),
    );
  },
});
