import { dense, choice, color, gp, input, node, number, output, rgba, vector, type Color, type Pull, type Sets, type Table, type Vector2, type Vector4, type View, setting, optional, typeOf } from "@gemma/core";
import { memo, vectors } from "@gemma/core/internal.ts";
import { column, canvas, field, moved, plate, row, type Pen } from "@gemma/ui";
import { around, clip, fitBoard, glass, gripLook, hairline, picture, plot, squareRule, view } from "./board.ts";
import { boxOf, caps, drawing, drawings, joins, recall, type Sketch } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { dash as dashedPath, tapered } from "./stroke.ts";
import { practice } from "./rail.ts";
import { ellipse } from "./outlines.ts";
import { band, grabbed, handlesSetting, ramp, boundedColor, opaque, stopsPort, tint, type Listed } from "./stops.ts";

const { abs, hypot, max, round } = Math, { minus } = vectors;
const sample = { width: 212, height: 36 }, sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const example = ellipse({ width: 440, height: 440 });
const parts = (n: number) => round(1000 * n) / 1000;
interface Brush {
  readonly gradient: "Linear" | "Radial"; readonly linear?: Vector4 | null; readonly radial?: Vector4 | null; readonly handles: Table<number>; readonly stops?: Listed;
  readonly cap: typeof caps[number]; readonly join: typeof joins[number];
}
interface Inks {
  readonly fill: readonly (Color | null | undefined)[]; readonly stroke: Color | null; readonly thickness: number | null; readonly taper: number | null; readonly dash: Vector2 | null; readonly dashOffset?: number | null;
}
const lineOf = ({ gradient }: Pick<Brush, "gradient">) => gradient === "Linear" ? "linear" : "radial";

const closed = (path: Path | null) => path?.contours.some(contour => contour.closed && contour.knots.length > 1) ?? false;

function rod(config: Pick<Brush, "gradient" | "linear" | "radial">, path: Path) {
  const [left, bottom, right, top] = recall(path)("box", boxOf), ends = config[lineOf(config)];
  if (!ends) return null;
  const [x0, y0, x1, y1] = ends;
  const half = [(right - left) / 2, (top - bottom) / 2];
  const place = (x: number, y: number): Vector2 => [left + half[0] * (1 + x), bottom + half[1] * (1 + y)];
  return { half, from: place(x0, y0), to: place(x1, y1) };
}

function painted(path: Path, config: Brush, { fill, stroke, thickness, taper, dash, dashOffset: offset }: Inks, names: readonly string[], title?: string) {
  const layer: { -readonly [K in keyof Sketch]: Sketch[K] } = { path }, colors = fill.filter(color => color != null).map(boundedColor);
  if (colors.length > 1 && closed(path)) {
    const line = rod(config, path), shade = ramp(fill, names, config.handles, config.stops, { title });
    if (line && shade) layer.fill = { gradient: config.gradient, from: line.from, to: line.to, stops: shade.colors.map((color, i) => [shade.stops[i], ...color]) };
  } else if (colors.length && closed(path)) layer.fill = colors[0];
  if (thickness !== null && thickness > 0 && stroke && dash && offset !== null) {
    const pen = { paint: boundedColor(stroke), width: thickness, offset, dash: dash[1] > 0 ? dash : [], cap: config.cap, join: config.join };
    if (taper && taper > 0 && (pen.dash.length || path.contours.some(c => !c.closed))) {
      const line = dashedPath(path, pen.dash, offset);
      return drawings.from([layer.fill ? layer : null, { path: tapered(line, pen, taper), fill: pen.paint }]);
    }
    layer.stroke = pen;
  }
  return drawings.from([layer]);
}

function gradient(p: Pen, brush: Brush, path: Path, view: View, { used, colors, stops: found }: NonNullable<ReturnType<typeof ramp>>) {
  const line = lineOf(brush), held = brush[line], shape = rod(brush, path);
  if (!held || !shape) return;
  const { from, to, half } = shape, a = view.at(from), b = view.at(to), locked = !!typeOf(line);
  const x = b[0] - a[0], y = b[1] - a[1], length = hypot(x, y), stops = brush.stops ? [0, 1] : found, last = stops.length - 1;
  const spotAt = (t: number) => gp.within([a[0] + x * t, a[1] + y * t], sheet, 10), spots = stops.map(spotAt);
  if (line === "radial" && max(abs(a[0]), abs(a[1]), length) < 1e5) p.circle(...a, length, { stroke: "#1a202390" });
  for (const ends of clip([a, b], sheet)) p.path(ends, { stroke: "steel", width: 3.4 });
  spots.forEach((place, i) => {
    const change = memo(({ dx, dy }: Pull) => {
      if (!dx && !dy) return { ends: held, handles: brush.handles };
      const forward = dx * x + dy * y, caught = grabbed(spots, stops, i, forward, dx * y - dy * x);
      if (caught && caught < last) {
        const at = moved(stops[caught], forward / length, 1 / length, { min: stops[caught - 1], max: stops[caught + 1] });
        return { handles: { ...brush.handles, [used[caught]]: at } };
      }
      const ends = [...held], k = caught ? 2 : 0;
      [dx, -dy].forEach((way, axis) => {
        const reach = half[axis] * view.scale;
        if (!reach) return;
        const old = ends[k + axis];
        ends[k + axis] = moved(old, way, 1 / reach, { stops: [-1, 0, 1] });
        if (!caught && line === "radial") ends[2 + axis] += ends[axis] - old;
      });
      return { ends: ends.map(parts) };
    });
    const inside = (k: number) => k > 0 && k < last, inner = inside(i), met = spots.some((spot, k) => inside(k) !== inner && hypot(...minus(spot, place)) < 0.5);
    const onDrag: Sets = {
      ...(inner ? met && !locked : !met || !locked) && { [line]: pull => change(pull).ends },
      ...(inner || met) && !brush.stops && { handles: pull => change(pull).handles },
    };
    p.circle(...place, inner ? 6.5 : 8, gripLook(11, { color: brush.stops ? undefined : colors[i], id: used[i], onDrag }));
  });
  if (brush.stops) found.forEach((t, i) => p.circle(...spotAt(t), 5, { fill: opaque(colors[i]), stroke: "cable", width: 2 }));
}

function shapeOf(path: Path | null) {
  const strip = canvas(sample.width, sample.height, p => {
    p.rect(0, 0, sample.width, sample.height, "glass");
    if (!path) p.show(null, 8, 0, sample.width - 16, sample.height, { align: "end" });
  });
  const face = gp.div().relative().child(strip);
  return path ? face.child(gp.canvas(surface => hairline(surface, path, around(boxOf(path), sample, 5), sample,
    { stroke: "#7ff5d0", ...closed(path) && { fill: "#7ff5d050" } }), sample).absolute().inset(0)) : face;
}

export default node({
  name: "Paint",
  description: "Fill and stroke a path",
  tags: ["fill", "stroke", "outline", "taper", "gradient", "color", "brush", "line", "dash", "dots", "width", "cap", "join", "style", "shape"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="M15.6 2.4 9.6 8.4" stroke="#ffd27a" stroke-width="2.2"/>
    <path d="M9.8 8.2C11.8 9.8 11 13 8.2 14.4C6 15.5 3.6 15.3 2 14.6C3.4 13.9 3.6 12.8 4 11.4C4.7 8.6 7.6 6.6 9.8 8.2Z" fill="#ff9f6b"/>
  </svg>`,
  settings: {
    gradient: setting(choice("Linear", "Radial"), "Linear"),
    handles: handlesSetting,
    cap: setting(choice(...caps), "Flat"),
    join: setting(choice(...joins), "Sharp"),
    square: setting(number(), null, "", { check: squareRule }),
  },
  inputs({ dash, gradient }) {
    const blends = Object.keys(typeOf<object>("fill") ?? {}).length > 1;
    return {
      path: input(path(), null, "The path to paint."),
      fill: i => input(optional(color()), tint(i), "A color for the inside; two or more make a gradient."),
      ...blends && gradient === "Linear" && { linear: input(vector(4), [-1, 0, 1, 0], "The start and the end of the gradient, from -1 to 1 across the path.") },
      ...blends && gradient === "Radial" && { radial: input(vector(4), [0, 0, 1, 0], "The middle and the rim of the gradient, from -1 to 1 across the path.") },
      ...blends && { stops: stopsPort },
      stroke: input(color(), rgba(0, 0, 0), "The color of the outline."),
      thickness: input(number({ min: 0 }), 8, "How thick the outline is."),
      taper: input(number({ min: 0, max: 0.5, unit: "%" }), 0, "How much of each end of an open line or dash narrows to a point."),
      dash: input(vector(2, { min: 0 }), [0, 0], "How long the dashes and the gaps between them are."),
      ...(typeOf("dash") !== undefined || Array.isArray(dash) && dash[1] > 0) && { dashOffset: input(number({ step: 5 }), 0, "How far the dashes are pushed along the outline.") },
    };
  },
  outputs: { drawing: output(drawing(), "The painted path.") },
  execute(given) {
    const { path, fill } = given;
    return path && { drawing: painted(dense(path), given, { ...given, fill: Object.values(fill) }, Object.keys(fill), "Fill") };
  },
  display(given, last) {
    const { fill, square } = given, preview = !typeOf("path") && given.path === null, path = preview ? given.taper ? practice : example : dense(given.path);
    const names = Object.keys(fill), values = Object.values(fill), open = !!path && !closed(path);
    const size = fitBoard(sheet, path && boxOf(path), square), at = view(size);
    const result = preview && path ? painted(path, given, { ...given, fill: values, dashOffset: given.dashOffset ?? undefined }, names) : dense(last.drawing ?? null);
    const blends = values.length > 1, shade = !open && ramp(values, names, given.handles, given.stops), line = lineOf(given);
    const face = plot({ ...size, sheet: glass, picture: result && picture([result], sheet, at) }, p => {
      if (!path) return void p.show(null, 0, 0, sheet.width, sheet.height, { color: "#ffffff" });
      if (preview) p.rect(0, 0, sheet.width, sheet.height, { fill: "#e2e6e7", opacity: 0.55 });
      if (shade) gradient(p, given, path, at, shade);
    });
    const dashed = typeOf("dash") !== undefined || !!given.dash && given.dash[1] > 0;
    return plate(row(
      column(
        shapeOf(preview ? null : path).ports({ input: "path" }),
        field("fill").opacity(open ? 0.55 : 1),
        blends && field(line, { names: ["", "", "", ""] }),
        blends && canvas(sample.width, 28, p => {
          p.rect(0, 0, sample.width, 28, "glass");
          if (shade) band(p, shade, 5, 5, sample.width - 10, 18);
          else p.show(null, 8, 0, sample.width - 16, 28, { align: "end" });
        }).ports({ input: "stops" }),
        field("stroke"),
        field("thickness", { step: 1 }), field("taper", { step: 0.01 }),
        field("dash", { names: ["Length", "Gap"], step: 1 }),
        dashed && field("dashOffset"),
      ),
      column(
        face.ports({ output: "drawing" }), field("gradient").opacity(shade ? 1 : 0.55),
        field("cap", { label: "Ends" }), field("join", { label: "Corners" }),
      ),
    ).style({ align_items: "FlexStart" }));
  },
});
