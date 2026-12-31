import { glance, gp, type Picture, type Vector2, type Vector3 } from "@gemma/core";
import { memo, plugged } from "@gemma/core/internal.ts";
import { pixelsAs } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { positionOf, type Location } from "@gemma/motion/elements.ts";
import { canvas, field, plate, readout, type Pen } from "@gemma/ui";
import { extent } from "@gemma/graphics/size.ts";
import { finder, width, height } from "./finder.ts";
import { mount, type Mounted } from "./panels.ts";
import { centerOf, covered, mapFits, project, projector, scaleAt, viewOf, type Camera, type View } from "./view.ts";

interface Seen { readonly position: Vector2; readonly depth: number; readonly state: keyof typeof states }
const states = {
  visible: "Visible", hidden: "Hidden", outside: "Outside", behind: "Behind camera", near: "Too near", far: "Too far",
};

const mapOf = memo((depthMap: Picture) => columnOf(depthMap, "r32f"));
const projectorOf = memo(projector);

const tidy = (n: number) => Math.round(n * 1e6) / 1e6;
const shades = ["#223f3f", "#2f5553", "#3f6b67", "#52827c", "#689a92", "#83b4aa"];

const judged = (camera: View, point: Vector3, visible: boolean | undefined): Seen => {
  const seen = project(camera, point);
  return seen.state === "visible" && visible === false ? { ...seen, state: "hidden" } : seen;
};

function relief(p: Pen, camera: View, depthMap: Picture, { left, top, w, h }: Mounted) {
  const map = glance(depthMap), { width, height } = depthMap, { frame } = camera, [middle, horizon] = centerOf(camera);
  if (!map) return;
  const depths = pixelsAs(map, "r32f");
  const spots = (count: number, small: number, size: number) => Array.from({ length: count }, (_, i) => {
    const at = Math.floor((i + 0.5) / count * small);
    return [at, Math.floor((at + 0.5) * size / small)];
  });
  const none = Math.fround(camera.far);
  const columns = Math.max(1, Math.round(w / 2)), rows = Math.max(1, Math.round(h / 2));
  const across = spots(columns, map.width, width), down = spots(rows, map.height, height);
  const xs = new Float64Array(columns * rows), ys = new Float64Array(columns * rows), zs = new Float64Array(columns * rows);
  for (let i = 0; i < zs.length; i++) {
    const [x, column] = across[i % columns], [y, row] = down[Math.floor(i / columns)];
    const depth = depths[y * map.width + x], size = 1 / scaleAt(camera, depth);
    zs[i] = depth < none ? depth : Infinity;
    xs[i] = ((column + 0.5) / width * frame[0] - middle) * size;
    ys[i] = (horizon - (row + 0.5) / height * frame[1]) * size;
  }
  const beside = (i: number, before: boolean, after: boolean, step: number) => {
    const a = before ? Math.abs(zs[i - step] - zs[i]) : Infinity, b = after ? Math.abs(zs[i + step] - zs[i]) : Infinity;
    return a === Infinity && b === Infinity ? 0 : a < b ? -step : step;
  };
  const level = (i: number) => {
    if (zs[i] === Infinity) return -1;
    const column = i % columns, across = beside(i, column > 0, column < columns - 1, 1);
    const down = beside(i, i >= columns, i < zs.length - columns, columns);
    if (!across || !down) return 0;
    const j = i + across, k = i + down, side = Math.sign(across * down);
    const ax = xs[j] - xs[i], ay = ys[j] - ys[i], az = zs[j] - zs[i], bx = xs[k] - xs[i], by = ys[k] - ys[i], bz = zs[k] - zs[i];
    const x = side * (ay * bz - az * by), y = side * (az * bx - ax * bz), z = side * (ax * by - ay * bx);
    const light = (0.3 * y - 0.5 * x - 0.8 * z) / Math.sqrt(x * x + y * y + z * z);
    return Math.max(0, Math.min(shades.length - 1, Math.floor(Math.abs(light) * shades.length)));
  };
  const paths = shades.map(() => "");
  for (let row = 0; row < rows; row++) {
    const y = gp.round(top + row / rows * h), y1 = gp.round(top + (row + 1) / rows * h);
    for (let from = 0, shade = level(row * columns), to; from < columns; from = to) {
      let next = -1;
      for (to = from + 1; to < columns && (next = level(row * columns + to)) === shade;) to++;
      const x = gp.round(left + from / columns * w), x1 = gp.round(left + to / columns * w);
      if (shade >= 0) paths[shade] += `M${x} ${y}H${x1}V${y1}H${x}Z`;
      shade = next;
    }
  }
  paths.forEach((d, i) => d && p.path(d, shades[i]));
}

function mark(p: Pen, { at }: Mounted, { position, state }: Seen) {
  const cx = width / 2, cy = height / 2, size = 1.35;
  const [x, y] = at(position), dx = x - cx, dy = y - cy;
  const reach = Math.min((cx - 8) / Math.abs(dx), (cy - 8) / Math.abs(dy));
  if (reach < 1) {
    const length = Math.hypot(dx, dy), [ux, uy] = [dx / length * size, dy / length * size], tip: Vector2 = [cx + dx * reach, cy + dy * reach];
    const corner = (side: number): Vector2 => [tip[0] - 7 * ux - side * 4 * uy, tip[1] - 7 * uy + side * 4 * ux];
    return p.path(gp.trail([tip, corner(1), corner(-1)], true), "hand");
  }
  const dot = gp.oval([x, y], size * (state === "visible" ? 3 : 2.6));
  if (state === "visible") return p.path(dot, { stroke: "#0c1517", width: 1.4, fill: "cable" });
  if (state !== "hidden") return p.path(dot, "quiet");
  p.path(dot, { stroke: "#0c1517", width: 3.4 });
  p.path(dot, { stroke: "bright", width: 1.4 });
}

type Row = {
  /** The camera to look through. */
  camera: Camera;
  /** The point in space to look for. */
  place: Location;
  /** The depth map from Render, to notice things standing in front. */
  depthMap?: Picture;
  /** How far a point may lie behind a surface and still count as seen. */
  depthMargin: number;
};

type Result = {
  /** Where the point falls in the picture, in pixels right of and above the middle. */
  position: Vector2;
  /** How far it is from the camera. */
  depth: number;
  /** Whether the camera sees it. */
  visible: boolean | undefined;
};

export default class ProjectPoint {
  static meta = {
    name: "Project Point",
    description: "Find where a 3D point falls in the frame of a camera, how deep it lies and whether the camera sees it",
    tags: ["3d", "projection", "point", "position", "screen", "label", "2d", "depth", "overlay", "visible", "visibility", "hidden", "camera",
      "occlusion", "scene", "annotation", "billboard", "anchor", "text"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <rect x="1.8" y="6.2" width="10" height="10" rx="1"/><path d="M14.4 3.6L8 9.9"/><circle cx="15.2" cy="2.9" r="1.1" fill="currentColor"/><circle cx="6.9" cy="10.9" r="1.1" fill="currentColor"/>
    </svg>`,
  };
  depthMargin = 0;

  execute({ camera, place, depthMap, depthMargin }: Row): Result {
    const point = positionOf(place);
    if (!point) throw "The point is outside the range of coordinates";
    const view = viewOf(camera), seen = projectorOf(view)(point), [width, height] = view.frame;
    const position: Vector2 = [tidy(seen.position[0] - width / 2), tidy(height / 2 - seen.position[1])];
    const visible = depthMap && !mapFits(view, depthMap) ? undefined
      : seen.state === "visible" && !(depthMap && covered(view, depthMap, mapOf(depthMap), seen, depthMargin));
    return { position, depth: seen.depth, visible };
  }

  display({ camera: given, place, depthMap, depthMargin }: Partial<Row>, result?: Result) {
    const visible = result?.visible;
    const mapped = plugged("depthMap"), camera = given && viewOf(given), point = positionOf(place);
    const clear = camera && (!depthMap || mapFits(camera, depthMap));
    const seen = camera && point && judged(camera, point, visible);
    const view = canvas(width, height, p => {
      if (!camera) return finder(p, null);
      const frame = mount(camera, { width, height });
      finder(p, camera, () => {
        if (clear && depthMap) relief(p, camera, depthMap, frame);
      });
      if (seen) mark(p, frame, seen);
    });
    const state = seen && clear ? states[seen.state] : camera && !clear && depthMap && depthMargin !== undefined ? "Wrong map shape" : null;
    const card = plate(
      view.ports({ input: "camera", at: 0.3 }).ports({ input: "place", at: 0.7 }),
      field(">position"), field(">depth"),
      readout(state, { color: visible ? "cable" : "quiet" }).ports({ output: "visible" }),
      mapped ? readout(extent(depthMap)).ports({ input: "depthMap" }) : field("depthMap"),
      mapped && field("depthMargin", { min: 0 }),
    );
    return mapped ? card : card.hide("depthMargin");
  }
}
