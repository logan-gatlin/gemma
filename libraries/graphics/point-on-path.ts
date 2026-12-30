import { all, dense, gp, type Transform, type Vector2, type View, type Unit, type Span, type Range } from "@gemma/core";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { vectors, plugged } from "@gemma/core/internal.ts";
import { apart, fitBoard, outline, plot, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { type Path } from "./knots.ts";
import { measure } from "./measure.ts";
import { carriage, inside, neat, practice, rider, stand, type Rail } from "./rail.ts";

const { abs, atan2, floor } = Math, { plus } = vectors;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", row = 47;

function survey(path: Path, at: number | null) {
  const line = measure(path), { length } = line;
  if (!Number.isFinite(length)) throw "The path is too large";
  return { line, length, place: at === null ? null : line.at(at * length) };
}

const frame = ({ position, tangent, normal }: NonNullable<ReturnType<ReturnType<typeof measure>["at"]>>) => tangent && normal && { x: tangent, y: normal, origin: position };

function cross(p: Pen, at: Vector2, [x, y]: Vector2, length: number) {
  const arrow = (way: Vector2, color: string) => {
    const end = plus(at, way, length), base = plus(end, way, -7), normal = [-way[1], way[0]];
    p.path([at, plus(end, way, -4)], { stroke: color, width: 2.2 });
    p.path(gp.trail([end, plus(base, normal, 3.6), plus(base, normal, -3.6)], true), { fill: color });
  };
  arrow([y, -x], "y");
  arrow([x, y], "x");
}

function crowd(p: Pen, transforms: readonly Transform<2>[], to: View) {
  const spots = transforms.map(({ origin, x: [x, y] }) => ({ at: to.at(origin), way: [x, -y] as const })).filter(({ at }) => inside(at, sheet));
  if (!spots.length) return;
  const few = apart(spots.map(({ at }) => at)) >= 20, r = few ? 3.6 : 2;
  if (few) for (const { at, way } of spots) cross(p, at, way, 17);
  p.path(spots.map(({ at }) => gp.oval(at, r)).join(""), { fill: "#0f1416" });
}

const lines = ["transform", "position", "tangent", "normal", "distance", "length"] as const;
type Line = typeof lines[number];
function register(results: { readonly [K in Line]?: number | Vector2 | Transform<2> | null }) {
  const { width } = sheet;
  const panel = canvas(width, lines.length * row, p => {
    p.rect(0, 0, width, lines.length * row, "glass");
    lines.forEach((name, i) => {
      const y = i * row, value = results[name], middle = y + row / 2;
      if (i) p.path([[10, y], [width - 10, y]], { stroke: "#2c4144" });
      if (name === "normal" || name === "tangent") {
        const color = name === "tangent" ? "x" : "y";
        p.path(`M12 ${middle}h13`, { stroke: color, width: 2.2 });
        p.path(`M23 ${middle - 4}l8 4l-8 4Z`, { fill: color });
      }
      if (!value || typeof value === "number") return p.show(value ?? null, 12, y, width - 24, row, { align: "end", size: 15 });
      const turn = "origin" in value, numbers = turn ? [...value.origin, atan2(value.x[1], value.x[0]) * 180 / Math.PI] : value;
      const trace = turn ? 1e-9 : 1e-13 * (name === "position" ? Number(results.length) : 1), room = turn ? 81 : 100;
      numbers.forEach((n, j) => {
        const x = width - 9 - (numbers.length - j) * room;
        p.show("XY∠"[j], x, y, 11, row, { size: 12, color: ["x", "y", "quiet"][j] });
        p.show(abs(n) < trace ? 0 : n, x + 13, y, room - 17, row, { align: "end", size: turn ? 13 : 15, unit: j === 2 ? "°" : "" });
      });
    });
  });
  return lines.reduce((part, output, i) => part.ports({ output, at: (i + 0.5) / lines.length }), panel);
}

type Row = {
  /** The path to follow. */
  path: Path | null;
  /** How far along the path to go, from 0 to 1. */
  progress: Unit<"%"> & Span<0, 1> | null;
};

type Result = {
  /** The place reached on the path. */
  position: Vector2 | null;
  /** The direction the path runs there. */
  tangent: Vector2 | null;
  /** The direction straight away from the path there. */
  normal: Vector2 | null;
  /** The place and direction together, to put something on the path. */
  transform: Transform<2> | null;
  /** How far that is from the start, along the path. */
  distance: number | null;
  /** How long the whole path is. */
  length: number | null;
};

export default class PointOnPath {
  static meta = {
    name: "Point on Path",
    description: "Find a place on a path and which way it runs there",
    tags: ["sample path", "curve", "along path", "motion", "position", "normal", "direction", "tangent", "distance", "follow", "length", "arrow", "measure"],
    accent,
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.5 14.5C2.5 9.5 5.5 9.5 8 9.5S15.5 9 15.5 3.5" stroke="#b18cff"/>
      <path d="M8 9.5V3.4M6.2 5.2L8 3.4l1.8 1.8" stroke="#ffd27a"/><circle cx="8" cy="9.5" r="2" fill="#ffd27a"/>
    </svg>`,
  };
  progress: Unit<"%"> & Span<0, 1> = 0.5;
  square: Range<0.000001> | null = null;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ path, progress }) => {
      if (path === null) return { position: null, tangent: null, normal: null, transform: null, distance: null, length: null };
      const { place, length } = survey(dense(path), progress);
      return {
        position: place && place.position, tangent: place && place.tangent, normal: place && place.normal,
        transform: place && frame(place), distance: place && place.distance, length,
      };
    });
  }

  display({ path: input, progress }: Row) {
    const { outputs, index } = all<PointOnPath>(), result = outputs[index];
    const path = plugged("path") ? dense(input) : practice, size = fitBoard(sheet, path && boxOf(path), this.square), to = view(size);
    const others: Transform<2>[] = [];
    outputs.forEach(({ transform }, i) => { if (i !== index && transform) others.push(transform); });
    const found = path && (path === practice || result?.length != null) ? survey(path, progress) : null;
    const face = plot({ ...size, zoomTo: value => { this.square = value; }, lines(p) {
      outline(p, path, to, sheet, accent, { trace: true });
      if (found?.place) outline(p, found.line.slice(0, found.place.distance), to, sheet, accent);
    } }, p => {
      if (!found) return void p.show(null, 0, 0, sheet.width, sheet.height);
      if (others.length) crowd(p, others, to);
      if (path === practice) p.rect(0, 0, sheet.width, sheet.height, { fill: "#f7f3e4", opacity: 0.45 });
      if (!found.place || !found.length || progress === null) return;
      const line = found.line as Rail, { place, along } = stand(line, progress, 0, to);
      if (!inside(place, sheet)) return;
      carriage(p, place, along, "progress");
      cross(p, place, along, 36);
      p.circle(...place, 3.4, "#0f1416");
      p.circle(...place, 2.2, plugged("progress") ? "cable" : "#fffef5");
      const move = rider(line, progress, to.scale);
      p.circle(...place, 13, { id: "carriage", cursor: "grab", onDrag: pull => {
        if (!pull.dx && !pull.dy) return { progress };
        const at = move(pull);
        return { progress: at < 0 || at > 1 ? neat(at - floor(at)) : at };
      } });
    });
    return plate(face.ports({ input: "path" }), field("progress", { min: 0, max: 1 }), register(result ?? {}));
  }
}
