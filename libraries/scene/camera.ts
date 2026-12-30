import { all, gp, type Handler, type Transform, type Vector2, type Vector3, type Degrees, type Range } from "@gemma/core";
import { clamp, loose, vectors, plugged } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, roundUp, steady, travel, words, column, type Look, type Pen } from "@gemma/ui";
import { three } from "@gemma/graphics/matrices.ts";
import { finder, height as glass, width } from "./finder.ts";
import { aim, cameras, lensFault, optics, stand, viewOf, type Camera as Framed, type Lens, type View } from "./view.ts";

type Key = "position" | "target";
interface Given { readonly position: Vector3 | Transform<3> | null; readonly target: Vector3 | null; readonly orbit: number | null; readonly lens?: Lens | null }
type Settings = ReturnType<typeof settingsOf>;
const { dot, minus, unit } = vectors;
const board = 168, rail = 66, heights = width - rail, plan = heights - 6, half = board / 2, pitch = 14, reach = 5, origo: Vector3 = [0, 0, 0];
const jacks = { position: 18, target: 65 }, rods = { position: heights + 18, target: heights + 48 };

function settingsOf(inputs: Given, aimed: boolean) {
  const { position: given, orbit, target: middle } = inputs, pose = given && "origin" in given ? given : null, place = given && "origin" in given ? given.origin : given;
  const oriented = !!pose && !aimed, spun = (vector: Vector3, around?: Vector3 | null) => orbit ? turned(vector, orbit, around) : vector;
  const known = Number.isFinite(orbit) && (!orbit || !!middle), position = place && known ? spun(place, middle) : null;
  const up: Vector3 = pose && known ? spun(pose.y) : [0, 1, 0];
  const target = oriented ? position && minus(position, spun(unit(pose.z) ?? pose.z)) : middle;
  const { lens = optics } = inputs;
  return { lens, position, target, up, oriented, orbit, middle };
}

function framed({ up, orbit }: Settings, position: Vector3, target: Vector3, lens: Lens): Framed {
  const [x, y, z] = minus(target, position), level = Math.hypot(x, z) > 1e-6 * Math.abs(y) || Math.abs(up[1]) < 1;
  return cameras.from({ ...lens, position, target, up: level ? up : turned([0, 0, Math.sign(y)], orbit ?? 0) });
}

function turned([x, y, z]: Vector3, degrees: number, middle?: Vector3 | null): Vector3 {
  const a = degrees * Math.PI / 180, [mx, , mz] = middle ?? origo, dx = x - mx, dz = z - mz;
  return [mx + dx * Math.cos(a) + dz * Math.sin(a), y, mz + dz * Math.cos(a) - dx * Math.sin(a)];
}

const needed = (...points: readonly (Vector3 | null)[]) => Math.max(...points.flatMap(point => point ?? 0).map(Math.abs)) / reach;

const tidy = (place: Vector3, square: number) => {
  const snap = 10 ** (Math.floor(Math.log10(square)) - 2);
  return three(i => Number((Math.round(place[i] / snap) * snap).toPrecision(10)));
};

const free = (place: Given["position"]): place is Vector3 => !!place && !("origin" in place);
function slide({ position, target, orbit }: Given, key: Key, along: readonly number[], square: number): Look["onDrag"] {
  if (plugged(key)) return { [key]: key === "position" ? position : target };
  return ({ dx, dy }) => {
    const from = key === "position" ? position : target, way = [dx, -dy, dy], spins = key === "position" && along.length > 1 && !!orbit;
    if (!free(from)) return;
    if (spins && !dx && !dy) return { [key]: from };
    const place: [number, number, number] = [...spins ? turned(from, orbit, target) : from];
    for (const i of along) place[i] = moved(place[i], way[i], square / pitch);
    return { [key]: spins ? tidy(turned(place, -orbit, target), square) : place };
  };
}

function around({ position, target, up, orbit }: Settings, initial: Given["position"]): Handler {
  return ({ dx, dy }) => {
    if (!position || !target) return;
    if (!dx && !dy) return { position: initial };
    const offset = minus(position, target), distance = Math.hypot(...offset), level = aim(origo, up, [0, 0, -1]);
    if (!distance || !level) return;
    const { right, up: ahead } = level, limit = 89.5 * Math.PI / 180;
    const azimuth = Math.atan2(dot(offset, right), dot(offset, ahead)) - dx * Math.PI / width;
    const height = clamp(Math.asin(clamp(dot(offset, up) / distance, -1, 1)) + dy * Math.PI / 2 / glass, -limit, limit), flat = distance * Math.cos(height);
    const place = three(i => target[i] + flat * (Math.sin(azimuth) * right[i] + Math.cos(azimuth) * ahead[i]) + distance * Math.sin(height) * up[i]);
    return { position: tidy(turned(place, -(orbit ?? 0), target), distance / 10) };
  };
}

function body(p: Pen, [x, y]: Vector2, [ahead, aside]: Vector2, onDrag: Look["onDrag"]) {
  const opacity = loose("position");
  const slab = (a: number, b: number, w: number) => gp.trail([[a, -w], [b, -w], [b, w], [a, w]].map(([far, side]): Vector2 => [x + ahead * far - aside * side, y + aside * far + ahead * side]), true);
  p.path(slab(4, 13, 4.5), { fill: "handle", lift: 1.6, onDrag, cursor: "grab" });
  p.path(slab(-8, 4.5, 8), { fill: "handle", lift: 1.6, onDrag, cursor: "grab" });
  p.path(slab(12.4, 13.6, 4), { fill: "bright", opacity });
  p.circle(x - 1.5 * ahead, y - 1.5 * aside, 2.6, { fill: "quiet", opacity });
}
const plus = ([x, y]: Vector2, r: number) => `M${x - r} ${y}h${2 * r}M${x} ${y - r}v${2 * r}`;

function table(p: Pen, given: Given, settings: Settings, camera: View | null | undefined, square: number, zoomTo: (square: number) => void) {
  const least = needed(settings.position, settings.oriented ? null : settings.target), fresh = roundUp(Math.max(square, least)), held = steady(fresh, old => old >= fresh);
  const scale = pitch / travel("square", held), center: Vector2 = [plan / 2, half], end = reach * pitch, px = (n: number) => gp.round(clamp(n * scale, -end, end));
  p.rect(0, 0, plan, board, "paper", () => {
    let grid = "";
    for (let x = center[0] % pitch; x < plan; x += pitch) grid += `M${x} 1.5v${board - 3}`;
    for (let i = -reach; i <= reach; i++) grid += `M1.5 ${half + i * pitch}h${plan - 3}`;
    p.path(grid, { stroke: "#b9cbc6", width: 0.8 });
    p.path([[2, half], [plan - 2, half]], { stroke: "x", width: 1.2 });
    p.path([[center[0], 2], [center[0], board - 2]], { stroke: "z", width: 1.2 });
    p.show("X", plan - 9, half - 10, undefined, undefined, { color: "x", size: 12 });
    p.show("Z", center[0] + 8, board - 10, undefined, undefined, { color: "z", size: 12 });
    if (camera) {
      const { eye, right, forward, distance, height, frame, angle, shift } = camera, depth = settings.oriented ? Math.min(camera.far, 20 * held) : distance;
      const wide = height * frame[0] / frame[1] * (angle ? depth / distance : 1), start = angle ? 0 : wide, sides = [shift[0] - 0.5, shift[0] + 0.5];
      const at = (depth: number, side: number) => [0, 2].map((i, axis) => center[axis] + (eye[i] + forward[i] * depth + right[i] * side) * scale) as unknown as Vector2;
      p.path(gp.trail([at(0, sides[0] * start), at(depth, sides[0] * wide), at(depth, sides[1] * wide), at(0, sides[1] * start)], true), { fill: "#23877330", stroke: "#237a68", width: 1.2 });
    }
    p.path(`M${plan - 9 - pitch} ${board - 15}v6h${pitch}v-6`, { stroke: "quiet", width: 1.5 });
    p.show(words(held), plan - 9, board - 24, undefined, undefined, { color: "quiet", size: 12, align: "end" });
  });
  p.rect(heights, 0, rail, board, "paper");
  for (let i = -reach; i <= reach; i++) for (const [x, way] of [[heights + 3, 1], [width - 3, -1]])
    p.path(`M${x} ${half + i * pitch}h${way * (i % reach ? 2 : 4)}`, { stroke: "quiet" });
  p.path([[heights + 2, half], [width - 2, half]], { stroke: "y", width: 1.2 });
  p.show("Y", heights + rail / 2, 11, undefined, undefined, { color: "y", size: 12 });
  for (const [key, x] of Object.entries(rods)) {
    const free = loose(key);
    if (free < 1) p.path([[x, 8], [x, board - 8]], { stroke: "quiet", opacity: 1 - free });
    p.path([[x, 8], [x, board - 8]], { stroke: "steel", width: 4, opacity: free });
  }

  const flat = camera ? Math.hypot(camera.forward[0], camera.forward[2]) : 0;
  const heading: Vector2 = !camera ? [0, -1] : flat > 1e-6 ? [camera.forward[0] / flat, camera.forward[2] / flat] : [camera.up[0], camera.up[2]];
  for (const key of ["target", "position"] as const) {
    const place = key === "target" ? settings.middle : settings.position;
    if (!place || settings.oriented && key === "target" && !settings.orbit) continue;
    const spot: Vector2 = [center[0] + px(place[0]), center[1] + px(place[2])], x = rods[key], y = half - px(place[1]), onDrag = slide(given, key, [0, 2], held);
    if (key === "position") body(p, spot, heading, onDrag);
    else p.circle(...spot, 9, { fill: "handle", cursor: "grab", onDrag }, () => p.path(plus(spot, 4), { stroke: "x", width: 1.6 }));
    p.rect(x - 13, y - 7, 26, 14, { fill: "handle", radius: 3, cursor: "ns-resize", onDrag: slide(given, key, [1], held) }, () => {
      p.path(`M${x - 10.5} ${y}h4.5M${x + 6} ${y}h4.5`, { stroke: "bright", width: 1.4 });
      if (key === "position") p.circle(x, y, 3.2, { stroke: "bright", width: 1.4 });
      else p.path(plus([x, y], 3.4), { stroke: "bright", width: 1.4 });
    });
  }
  const zoom = (x: number, sign: string, next: number, works: boolean) => p.rect(x, 5, 26, 24, { fill: "key", onPress: works && (() => zoomTo(next)) }, () => p.show(sign, x, 5, 26, 24, { size: 18 }));
  zoom(5, "−", roundUp(held * 1.5), true);
  zoom(33, "+", roundUp(held / 2.5), roundUp(held / 2.5) >= least);
}

function readout(p: Pen, { position, target, lens, oriented }: Settings) {
  const flat = lens?.lens !== "Perspective", size = !lens || lensFault(lens) ? null : flat ? lens.height : lens.angle;
  p.rect(0, 0, width, 34, "glass");
  if (flat && size !== null) p.show("Ortho", 12, 0, 40, 34, { size: 12, color: "quiet", align: "start" });
  p.show(size, flat && size !== null ? 54 : 12, 0, 70, 34, { size: 14, align: "start", unit: flat ? undefined : "°" });
  if (oriented) return void p.show("Free aim", width - 94, 0, 82, 34, { align: "end", color: "cable" });
  p.show("To target", width - 158, 0, 60, 34, { size: 12, color: "quiet", align: "start" });
  p.show(position && target ? Math.hypot(...minus(position, target)) : null, width - 94, 0, 82, 34, { size: 14, align: "end" });
}

type Row = {
  /** Where the camera stands, or a transform for it to follow. */
  position: Vector3 | Transform<3> | null;
  /** The point it looks at. */
  target: Vector3 | null;
  /** How far it has gone around its target, in degrees. */
  orbit: Degrees | null;
  /** How the camera sees, from Lens, instead of a plain view. */
  lens?: Lens | null;
};

type Result = {
  /** The camera, for Render. */
  camera: Framed | null;
};

export default class Camera {
  static meta = {
    name: "Camera",
    description: "Aim at a target or follow a 3D transform. Connect a Lens to change the view",
    tags: ["aim", "look at", "view", "perspective", "eye", "target", "orthographic", "isometric", "dolly", "projection", "frame", "lens", "field of view", "fov", "3d",
      "scene", "orbit", "fly around", "turntable", "aspect"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 5.5h9v7.5h-9zM10.5 9.2l6-4v8.1l-6-4"/>
    </svg>`,
  };
  square: Range<0.000001> = 200;
  position: Vector3 | Transform<3> = stand.position;
  target: Vector3 = stand.target;
  orbit: Degrees = 0;

  execute(rows: readonly Row[]): Result[] {
    const aimed = plugged("target");
    return rows.map(given => {
      const settings = settingsOf(given, aimed), { position, target, lens } = settings;
      if (!position || !target || !lens) return { camera: null };
      const camera = framed(settings, position, target, lens);
      viewOf(camera);
      return { camera };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Camera>(), held = outputs[index]?.camera;
    const camera = held && viewOf(held);
    const settings = settingsOf(given, plugged("target")), { target, oriented } = settings;
    return plate(column(
      canvas(width, glass, p => {
        finder(p, camera, (sight, [x, y]) => {
          const plumb = !oriented && !!target?.[1] && sight(target, [target[0], 0, target[2]]);
          if (plumb) p.path(plumb, { stroke: "hand", width: 1.2, opacity: 0.6 });
          if (x > 12 && x < width - 12 && y > 12 && y < glass - 12) p.path(`M${x - 8} ${y}h5M${x + 3} ${y}h5M${x} ${y - 8}v5M${x} ${y + 3}v5`, { stroke: "hand", width: 1.6 });
        });
        if (camera && !plugged("position")) p.rect(0, 0, width, glass, { cursor: "grab", onDrag: around(settings, given.position) });
      }).ports({ output: "camera" }),
      canvas(width, 34, p => readout(p, settings)).ports({ input: "lens" }),
      canvas(width, board, p => table(p, given, settings, camera, this.square, square => { this.square = square; })).ports({ input: "position", at: jacks.position / board }).ports({ input: "target", at: jacks.target / board }),
      field("orbit", { step: 1 }),
    ));
  }
}
