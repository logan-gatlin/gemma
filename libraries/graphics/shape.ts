import { gp, type Handler, type Percent, type Range, type Span, type Step, type Vector2 } from "@gemma/core";
import { plugged } from "@gemma/core/internal.ts";
import { field, moved, plate } from "@gemma/ui";
import { clip, fitBoard, handle, kept, limits, outline, pitch, plot, slide, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { deepest, ellipse, line, maxSides, polygon, rectangle, star, starFrame } from "./outlines.ts";
import type { Path } from "./knots.ts";

const shapes = {
  Line: line, Rectangle: rectangle, Ellipse: ellipse, Polygon: polygon, Star: star,
};
const accent = "#6db8ff";
const size = { width: 212, height: 110 };

function endpoint(side: number, position: Vector2, width: number, height: number, square: number): Handler {
  const most = limits(size, square), fixed = plugged("position"), locked = [plugged("width"), plugged("height")];
  const shift = (axis: 0 | 1, way: number) => {
    const end = position[axis] + side * (axis ? height : width) / 2;
    return locked[axis] ? 0 : moved(end, way, square / pitch, kept(end, most[axis])) - end;
  };
  const tidy = (from: number, by: number) => by ? Number((from + by).toFixed(6)) : from;
  return ({ dx, dy }) => {
    const x = shift(0, dx), y = shift(1, -dy);
    return {
      ...!fixed && !locked.every(Boolean) && { position: [tidy(position[0], x / 2), tidy(position[1], y / 2)] },
      width: tidy(width, side * x * (fixed ? 2 : 1)),
      height: tidy(height, side * y * (fixed ? 2 : 1)),
    };
  };
}

type Row = {
  /** Where the middle lies, in pixels right of and above the middle of the picture. */
  position: readonly [Step<10>, Step<10>];
  /** How wide the shape is. */
  width: Step<10>;
  /** How high the shape is. */
  height: Step<10>;
  /** How round the corners are. */
  cornerRadius: Range<0> & Step<5>;
  /** How many sides the polygon has. */
  sides: Range<3, typeof maxSides> & Step<1>;
  /** How many points the star has. */
  points: Range<3, typeof maxSides> & Step<1>;
  /** How far each cut goes from the line between two points toward the center. */
  cutDepth: Percent<0, typeof deepest> & Span<0, typeof deepest>;
};

type Result = {
  /** The outline of the shape. */
  path: Path;
};

export default class Shape {
  static meta = {
    name: "Shape",
    description: "A line, rectangle, ellipse, polygon or star as a path",
    tags: ["line", "path", "rectangle", "square", "ellipse", "circle", "oval", "polygon", "triangle", "outline", "hexagon", "star", "vector", "pentagon", "rounded corners"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linejoin="round">
      <circle cx="6.4" cy="6.4" r="4.6" stroke="#6db8ff"/><path d="M7.5 9.5H16V16H7.5Z" stroke="#ffd27a"/>
    </svg>`,
  };
  position: readonly [Step<10>, Step<10>] = [0, 0];
  width: Step<10> = 400;
  height: Step<10> = 300;
  cornerRadius: Range<0> & Step<5> = 0;
  sides: Range<3, typeof maxSides> & Step<1> = 6;
  points: Range<3, typeof maxSides> & Step<1> = 5;
  cutDepth: Percent<0, typeof deepest> & Span<0, typeof deepest> = 5 - 2 * Math.sqrt(5);
  shape: keyof typeof shapes = "Rectangle";
  square: Range<0.000001> | null = null;

  execute(row: Row): Result {
    return { path: shapes[this.shape](row) };
  }

  display({ position, width, height, points, cutDepth, cornerRadius }: Partial<Row>, result?: Result) {
    const { shape, square } = this, pointed = shape === "Star", rounded = pointed || shape === "Rectangle" || shape === "Polygon";
    const path = result?.path, sheet = fitBoard(size, path && boxOf(path), square), at = view(sheet), line = shape === "Line";
    const frame = plot({ ...sheet, zoomTo: value => { this.square = value; }, lines(p) {
      outline(p, path, at, size, accent);
      if (!position || width === undefined || height === undefined || line || shape === "Rectangle") return;
      const rim = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => at.at([position[0] + a * width / 2, position[1] + b * height / 2]));
      for (const box of clip(rim, size, true)) p.draw.path(gp.trail(box, true), { stroke: "#5d6a6e70", strokeWidth: 0.8 });
    } }, p => {
      if (!path || !position || width === undefined || height === undefined) return void p.show(null, 0, 0, size.width, size.height);
      const [x, y] = position, unit = 2 * sheet.square / pitch;
      const pin = (point: Vector2, onDrag: Handler, cross = false) => {
        const [u, v] = at.at(point);
        if (u < -6 || u > size.width + 6 || v < -6 || v > size.height + 6) return;
        handle(p, [u, v], { port: cross ? "position" : ["width", "height"], cross, onDrag });
      };
      if (line) for (const side of [-1, 1]) pin([x + side * width / 2, y + side * height / 2], endpoint(side, position, width, height, sheet.square));
      else pin([x + Math.abs(width) / 2, y - Math.abs(height) / 2], ({ dx, dy }) => ({
        width: moved(width, dx, unit, { min: 0 }),
        height: moved(height, dy, unit, { min: 0 }),
      }));
      pin(position, slide(position, sheet), true);
      if (pointed && points !== undefined && cutDepth !== undefined && cornerRadius !== undefined) {
        const { notch } = starFrame({ position, width, height, points, cornerRadius });
        const [cx, cy] = at.at(position), [u, v] = at.at(notch(cutDepth)), length = Math.hypot(cx - u, cy - v);
        if (length < 14 || u < 0 || u > size.width || v < 0 || v > size.height) return;
        const project = (dx: number, dy: number) => (dx * (cx - u) + dy * (cy - v)) / length;
        const onDrag: Handler = ({ dx, dy }) => {
          const way = project(dx, dy);
          if (!way) return { cutDepth };
          let low = 0, high = deepest;
          for (let i = 0; i < 18; i++) {
            const depth = (low + high) / 2, [px, py] = at.at(notch(depth));
            if (project(px - u, py - v) < way) low = depth;
            else high = depth;
          }
          const change = (low + high) / 2 - cutDepth;
          return { cutDepth: moved(cutDepth, way, change / way, { min: 0, max: deepest }) };
        };
        handle(p, [u, v], { port: "cutDepth", r: 5, hitRadius: 8, onDrag });
      }
    });
    const bounds = line ? {} : { min: 0 };
    if (!rounded) frame.hide("cornerRadius");
    if (!pointed) frame.hide("points").hide("cutDepth");
    if (shape !== "Polygon") frame.hide("sides");
    return plate(
      frame.ports({ output: "path" }), field("shape", { label: "" }), field("position"),
      field("width", bounds), field("height", bounds),
      rounded && field("cornerRadius"), shape === "Polygon" && field("sides"),
      pointed && field("points"), pointed && field("cutDepth"),
    );
  }
}
