import { all, dense, gp, rgba, type Color, type Handler, type Percent, type Pull, type Range, type Several, type Step, type Table, type Vector2, type Vector4, type View } from "@gemma/core";
import { controlDrag, internal, plugged, rowKeys, vectors } from "@gemma/core/internal.ts";
import { column, canvas, field, moved, plate, row, type Pen } from "@gemma/ui";
import { around, clip, fitBoard, glass, gripLook, hairline, picture, plot, view } from "./board.ts";
import { boxOf, caps, drawings, joins, recall, type Drawing, type Sketch } from "./drawing.ts";
import type { Path } from "./knots.ts";
import { dash as dashedPath, tapered } from "./stroke.ts";
import { practice } from "./rail.ts";
import { ellipse } from "./outlines.ts";
import { band, grabbed, ramp, boundedColor, opaque, tint } from "./stops.ts";

const { abs, hypot, max, round } = Math, { minus } = vectors;
const sample = { width: 212, height: 36 }, sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const example = ellipse({ width: 440, height: 440 });
const parts = (n: number) => round(1000 * n) / 1000;
type Brush = Pick<Paint, "gradient" | "handles" | "cap" | "join"> & Pick<Row, "linear" | "radial" | "stops">;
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

function painted(path: Path, config: Brush, { fill, stroke, thickness, taper, dash, dashOffset }: Row, names: readonly string[], title?: string) {
  const layer: { -readonly [K in keyof Sketch]: Sketch[K] } = { path }, colors = fill.filter(color => color != null).map(boundedColor);
  if (colors.length > 1 && closed(path)) {
    const line = rod(config, path), shade = ramp(fill, names, config.handles, config.stops, { title });
    if (line && shade) layer.fill = { gradient: config.gradient, from: line.from, to: line.to, stops: shade.colors.map((color, i) => [shade.stops[i], ...color]) };
  } else if (colors.length && closed(path)) layer.fill = colors[0];
  const offset = dash?.[1] ? dashOffset : undefined;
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
  const { from, to, half } = shape, a = view.at(from), b = view.at(to), locked = plugged(line);
  const x = b[0] - a[0], y = b[1] - a[1], length = hypot(x, y), stops = brush.stops ? [0, 1] : found, last = stops.length - 1;
  const spotAt = (t: number) => gp.within([a[0] + x * t, a[1] + y * t], sheet, 10), spots = stops.map(spotAt);
  if (line === "radial" && max(abs(a[0]), abs(a[1]), length) < 1e5) p.circle(...a, length, { stroke: "#1a202390" });
  for (const ends of clip([a, b], sheet)) p.path(ends, { stroke: "steel", width: 3.4 });
  spots.forEach((place, i) => {
    const change = ({ dx, dy }: Pull) => {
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
    };
    const inside = (k: number) => k > 0 && k < last, inner = inside(i), met = spots.some((spot, k) => inside(k) !== inner && hypot(...minus(spot, place)) < 0.5);
    const onDrag: Handler = pull => {
      const { ends, handles } = change(pull);
      return {
        ...ends && (inner ? met && !locked : !met || !locked) && { [line]: ends },
        ...handles && (inner || met) && !brush.stops && { handles },
      };
    };
    p.circle(...place, inner ? 6.5 : 8, gripLook(11, { color: brush.stops ? undefined : colors[i], id: used[i], onDrag: inner || met ? onDrag : controlDrag(line, onDrag) }));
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

type Row = {
  /** The path to paint. */
  path: Path | null;
  /** A color for the inside; two or more make a gradient. */
  fill: Several<Color | null>;
  /** The start and the end of the gradient, from -1 to 1 across the path. */
  linear: Vector4 | null;
  /** The middle and the rim of the gradient, from -1 to 1 across the path. */
  radial: Vector4 | null;
  /** Where each color lies from 0 to 1, instead of the handles. */
  stops?: readonly (number | null)[] | null;
  /** The color of the outline. */
  stroke: Color | null;
  /** How thick the outline is. */
  thickness: Range<0> | null;
  /** How much of each end of an open line or dash narrows to a point. */
  taper: Percent<0, 0.5> | null;
  /** How long the dashes and the gaps between them are. */
  dash: readonly [Range<0>, Range<0>] | null;
  /** How far the dashes are pushed along the outline. */
  dashOffset: Step<5> | null;
};

type Result = {
  /** The painted path. */
  drawing: Drawing | null;
};

export default class Paint {
  static meta = {
    name: "Paint",
    description: "Fill and stroke a path",
    tags: ["fill", "stroke", "outline", "taper", "gradient", "color", "brush", "line", "dash", "dots", "width", "cap", "join", "style", "shape"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-linecap="round" stroke-linejoin="round">
      <path d="M15.6 2.4 9.6 8.4" stroke="#ffd27a" stroke-width="2.2"/>
      <path d="M9.8 8.2C11.8 9.8 11 13 8.2 14.4C6 15.5 3.6 15.3 2 14.6C3.4 13.9 3.6 12.8 4 11.4C4.7 8.6 7.6 6.6 9.8 8.2Z" fill="#ff9f6b"/>
    </svg>`,
  };
  static [internal] = {
    defaultValue(name: string) {
      if (/^fill\d+$/.test(name)) return tint(Number(name.slice(4)));
    },
  };
  fill: Color[] = [];
  linear: Vector4 = [-1, 0, 1, 0];
  radial: Vector4 = [0, 0, 1, 0];
  stroke: Color = rgba(0, 0, 0);
  thickness: Range<0> = 8;
  taper: Percent<0, 0.5> = 0;
  dash: readonly [Range<0>, Range<0>] = [0, 0];
  dashOffset: Step<5> = 0;
  gradient: "Linear" | "Radial" = "Linear";
  handles: Table<number> = {};
  cap: typeof caps[number] = "Flat";
  join: typeof joins[number] = "Sharp";
  square: Range<0.000001> | null = null;

  execute(given: readonly Row[]): Result[] {
    const { gradient, cap, join, handles } = this, names = rowKeys("fill");
    return given.map(row => {
      const { path, linear, radial, stops } = row;
      if (!path) return { drawing: null };
      const brush = { gradient, cap, join, handles, linear, radial, stops };
      return { drawing: painted(dense(path), brush, row, names, "Fill") };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Paint>(), made = outputs[index];
    const { fill, stops, linear, radial } = given, preview = !plugged("path") && given.path === null, path = preview ? given.taper ? practice : example : dense(given.path);
    const names = rowKeys("fill"), open = !!path && !closed(path);
    const size = fitBoard(sheet, path && boxOf(path), this.square), at = view(size);
    const brush: Brush = { gradient: this.gradient, cap: this.cap, join: this.join, handles: this.handles, linear, radial, stops };
    const result = preview && path ? painted(path, brush, { ...given, dashOffset: given.dashOffset ?? 0 }, names) : dense(made?.drawing ?? null);
    const blends = fill.length > 1, shade = !open && ramp(fill, names, brush.handles, stops), line = lineOf(brush);
    const face = plot({ ...size, zoomTo: value => { this.square = value; }, sheet: glass, picture: result && picture([result], sheet, at) }, p => {
      if (!path) return void p.show(null, 0, 0, sheet.width, sheet.height, { color: "#ffffff" });
      if (preview) p.rect(0, 0, sheet.width, sheet.height, { fill: "#e2e6e7", opacity: 0.55 });
      if (shade) gradient(p, brush, path, at, shade);
    });
    const dashed = plugged("dash") || !!given.dash && given.dash[1] > 0;
    if (!blends) face.hide("stops");
    if (!blends || line !== "linear") face.hide("linear");
    if (!blends || line !== "radial") face.hide("radial");
    if (!dashed) face.hide("dashOffset");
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
  }
}
