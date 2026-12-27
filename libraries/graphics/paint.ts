import { choice, color, gp, input, instruments, node, number, output, ui, vector, type Color, type Table, type Vector2, type Vector4, setting, optional, typeOf } from "@gemma/core";
import { dense, plural } from "@gemma/core/internal.ts";
import { board, clip, fitted, glass, picture, slats, squareRule, view } from "./board.ts";
import { boxOf, caps, drawing, drawings, joins, recall, type Sketch } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { ellipse } from "./outlines.ts";
import { drop, grabbed, places, rgba, stopsSetting, tint } from "./stops.ts";

const { abs, hypot, max, round } = Math;
const sheet = { width: 264, height: 154 }, accent = "#ff9f6b";
const example = ellipse({ width: 440, height: 440 });
const parts = (n: number) => round(1000 * n) / 1000;
interface Brush {
  readonly gradient: "Linear" | "Radial"; readonly linear: Vector4; readonly radial: Vector4; readonly stops: Table<number>;
  readonly cap: typeof caps[number]; readonly join: typeof joins[number];
}
interface Inks {
  readonly fill: readonly (Color | null | undefined)[]; readonly stroke: Color | null; readonly thickness: number | null; readonly dash: Vector2 | null; readonly dashOffset?: number | null;
}
const lineOf = ({ gradient }: Pick<Brush, "gradient">) => gradient === "Linear" ? "linear" : "radial";

const closed = (path: Path | null) => path?.contours.some(contour => contour.closed && contour.knots.length > 1) ?? false;

function rod(config: Pick<Brush, "gradient" | "linear" | "radial">, path: Path) {
  const [left, bottom, right, top] = recall(path)("box", boxOf), [x0, y0, x1, y1] = config[lineOf(config)];
  const half = [(right - left) / 2, (top - bottom) / 2];
  const place = (x: number, y: number): Vector2 => [left + half[0] * (1 + x), bottom + half[1] * (1 + y)];
  return { half, from: place(x0, y0), to: place(x1, y1) };
}

const usedOf = (names: readonly string[], fills: Inks["fill"]) => names.filter((_, i) => fills[i]);

function painted(path: Path, config: Brush, { fill, stroke, thickness, dash, dashOffset: offset }: Inks, names: readonly string[]) {
  const layer: { -readonly [K in keyof Sketch]: Sketch[K] } = { path }, colors = fill.filter(color => color != null).map(rgba);
  if (colors.length > 1 && closed(path)) {
    const { from, to } = rod(config, path), at = places(config.stops, usedOf(names, fill));
    layer.fill = { gradient: config.gradient, from, to, stops: colors.map((color, i) => [at[i], ...color]) };
  } else if (colors.length && closed(path)) layer.fill = colors[0];
  if (thickness !== null && thickness > 0 && stroke && dash && offset !== null) layer.stroke = {
    paint: rgba(stroke), width: thickness, offset, dash: dash[1] > 0 ? dash : [], cap: config.cap, join: config.join,
  };
  return drawings.from([layer]);
}

export default node({
  name: "Paint",
  description: "Fill and stroke a path",
  tags: ["fill", "stroke", "outline", "gradient", "color", "brush", "line", "dash", "dots", "width", "cap", "join", "style", "shape"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="M15.6 2.4 9.6 8.4" stroke="#ffd27a" stroke-width="2.2"/>
    <path d="M9.8 8.2C11.8 9.8 11 13 8.2 14.4C6 15.5 3.6 15.3 2 14.6C3.4 13.9 3.6 12.8 4 11.4C4.7 8.6 7.6 6.6 9.8 8.2Z" fill="#ff9f6b"/>
  </svg>`,
  settings: {
    gradient: setting(choice("Linear", "Radial"), "Linear"),
    linear: setting(vector(4), [-1, 0, 1, 0]),
    radial: setting(vector(4), [0, 0, 1, 0]),
    stops: stopsSetting,
    cap: setting(choice(...caps), "Flat"),
    join: setting(choice(...joins), "Sharp"),
    square: setting(number(), null, "", { check: squareRule }),
  },
  inputs: ({ dash }) => ({
    path: input(path(), null, "The path to paint."),
    fill: i => input(optional(color()), tint(i), "A color for the inside; two or more make a gradient."),
    stroke: input(color(), [0, 0, 0], "The color of the outline."),
    thickness: input(number({ min: 0 }), 8, "How thick the outline is."),
    dash: input(vector(2, { min: 0 }), [0, 0], "How long the dashes and the gaps between them are."),
    ...(typeOf("dash") !== undefined || Array.isArray(dash) && dash[1] > 0) && { dashOffset: input(number({ step: 5 }), 0, "How far the dashes are pushed along the outline.") },
  }),
  outputs: { drawing: output(drawing(), "The painted path.") },
  types: {} as { data: { grade: { readonly i: number; readonly square: number } } },
  execute(given) {
    const { path, fill } = given;
    return path && { drawing: painted(dense(path), given, { ...given, fill: Object.values(fill) }, Object.keys(fill)) };
  },
  actions: {
    grade({ start, names, connected, data: { i, square }, dx, dy, moved }) {
      const used = usedOf(names.fill, Object.values(start.fill)), path = connected.includes("path") ? dense(start.path) : example;
      if (used.length < 2 || i >= used.length || !path || !closed(path) || !dx && !dy) return {};
      const { from, to, half } = rod(start, path), { at, scale } = view({ ...sheet, square });
      const [a, b] = [at(from), at(to)], along = [b[0] - a[0], b[1] - a[1]], long = hypot(...along);
      const stops = places(start.stops, used), last = used.length - 1, forward = dx * along[0] + dy * along[1];
      const held = grabbed(stops.map((t): Vector2 => [a[0] + along[0] * t, a[1] + along[1] * t]), stops, i, forward, dx * along[1] - dy * along[0]);
      if (held && held < last) {
        const place = long ? moved(stops[held], forward / long, 1 / long, { min: stops[held - 1], max: stops[held + 1] }) : stops[held];
        return { stops: { ...start.stops, [used[held]]: place } };
      }
      const line = lineOf(start), ends: [number, number, number, number] = [...start[line]], k = held ? 2 : 0;
      [dx, -dy].forEach((way, axis) => {
        const reach = half[axis] * scale;
        if (!reach) return;
        const by = moved(ends[k + axis], way, 1 / reach, { stops: [-1, 0, 1] }) - ends[k + axis];
        ends[k + axis] += by;
        if (!held && line === "radial") ends[2 + axis] += by;
      });
      return { [line]: ends.map(parts) };
    },
  },
  display(context) {
    const { config, ports } = context, preview = !ports.path.connected, path = preview ? example : ports.path.value;
    const size = { ...sheet, ...fitted(context, path && boxOf(path), sheet) }, { at, scale } = view(size);
    const names = ports.fill.map(({ name }) => name), fill = ports.fill.map(({ value }) => value), used = usedOf(names, fill), colors = fill.filter(color => color != null).map(rgba);
    const stroke = ports.stroke.value, thickness = ports.thickness.value, dash = ports.dash.value, dashOffset = ports.dashOffset.value ?? undefined;
    const result = preview ? painted(example, config, { fill, stroke, thickness, dash, dashOffset }, names) : context.outputs.drawing;
    const open = !!path && !closed(path), graded = used.length > 1 && closed(path);
    const ringed = !preview && !!path?.contours.every(contour => contour.closed) && !!dash && dash[1] <= 0;
    const beads: { readonly i: number; readonly place: Vector2; readonly color: Vector4; readonly end: boolean }[] = [];
    let ends: readonly [Vector2, Vector2] | null = null;
    if (path && graded) {
      const { from, to } = rod(config, path), [x0, y0] = at(from), [x1, y1] = at(to);
      ends = [[x0, y0], [x1, y1]];
      places(config.stops, used).forEach((t, i) => {
        const [x, y] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t];
        if (x > -10 && x < sheet.width + 10 && y > -10 && y < sheet.height + 10)
          beads.push({ i, place: [x, y], color: colors[i], end: i === 0 || i === used.length - 1 });
      });
      beads.sort((a, b) => Number(a.end) - Number(b.end));
    }
    const face = board({ ...size, note: !path && "—", sheet: glass, picture: result && picture([result], sheet, { scale }) }, p => {
      if (preview) p.veil({ ground: "#e2e6e7" });
      if (!ends) return;
      const [a, b] = ends, radius = hypot(b[0] - a[0], b[1] - a[1]);
      if (config.gradient === "Radial" && max(abs(a[0]), abs(a[1]), radius) < 1e5) p.draw.circle(...a, radius, { stroke: "#1a202390", strokeWidth: 1 });
      for (const [[x0, y0], [x1, y1]] of clip([a, b], sheet)) p.rod(x0, y0, x1, y1, 3.4);
      for (const { place, color, end } of beads) drop(p, place, color, end ? 7.5 : 6);
    }, graded ? [
      gp.div().absolute().left(0).top(0).size(sheet.width, sheet.height).overflowHidden().children(beads.map(({ i, place }) => instruments.grip(place, "grade", { i, square: size.square }, 18))),
    ] : []);

    return [ui.row([
      ui.column([
        ui.ports(ui.readout(preview || !path ? null : path.contours.length === 1 ? open ? "Open" : "Closed" : plural(path.contours.length, "contour")), { input: "path" }),
        instruments.colorList(context, "fill", { cover: color => open && color ? slats() : null }),
        ui.ports(instruments.colorField(context, "stroke"), { input: "stroke" }),
        ui.number("thickness", { step: 1 }),
        ui.vector("dash", ["Length", "Gap"], { step: 1 }),
        ui.number("dashOffset"),
      ]),
      ui.column([
        ui.ports(face, { output: "drawing" }),
        ui.select("gradient", { label: "Gradient", unused: used.length < 2 || open }),
        ui.select("cap", { label: "Ends", unused: ringed }),
        ui.select("join", { label: "Corners" }),
      ]),
    ], { gap: "section", align: "start" })];
  },
});
