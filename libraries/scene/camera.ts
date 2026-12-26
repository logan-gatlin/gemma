import { gp, input, instruments, node, number, output, transform, ui, union, vector, type Hand, type Numbers, type Press, type Tools, type Transform, type ValueOf, type Vector2, type Vector3, setting, optional, typeOf } from "@gemma/core";
import { clamp, keysOf, vectors } from "@gemma/core/internal.ts";
import { squareRule, steady, type Scaled } from "@gemma/graphics/board.ts";
import { crop } from "./clipping.ts";
import { box, finder, finderSize } from "./panels.ts";
import { aim, cameraShape, createCamera, lenses, lensFault, lensShape, optics, stand, type Camera } from "./view.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Key = "position" | "target";
type View = ValueOf<typeof lensShape>;
interface Given { readonly position: Vector3 | Transform<3> | null; readonly target: Vector3 | null; readonly orbit: number | null; readonly lens?: View | null }
type Settings = ReturnType<typeof settingsOf>;
interface Drag extends Pick<Hand, "dx" | "dy" | "moved"> { readonly start: Given; readonly inputs: { readonly orbit?: number | null }; readonly connected: readonly string[]; readonly data: { readonly square: number } }
const { dot, minus, unit } = vectors;
const pair = ([a, b]: Numbers): Vector2 => [a, b];
const places = ["position", "target"] as const, plain: View = { projection: lenses[0], angle: optics.angle, height: optics.height, frame: pair(optics.frame), clip: pair(optics.clip) };
const { width, height: glass } = finderSize;
const board = 168, rail = 66, heights = width - rail, plan = heights - 6, half = board / 2, pitch = 14, reach = 5;
const titles = { position: "Position", target: "Target" } as const, jacks = { position: 18, target: 18 + instruments.jack };
const rods = { position: heights + 18, target: heights + 48 }, grip = 28, origo: Vector3 = [0, 0, 0];

function settingsOf(inputs: Given, connected: readonly string[]) {
  const { position: given, orbit, target: middle } = inputs, pose = given && "origin" in given ? given : null, place = given && "origin" in given ? given.origin : given;
  const oriented = !!pose && !connected.includes("target"), spun = (vector: Vector3, around?: Vector3 | null) => orbit ? turned(vector, orbit, around) : vector;
  const known = Number.isFinite(orbit) && (!orbit || !!middle), position = place && known ? spun(place, middle) : null;
  const up: Vector3 = pose && known ? spun(pose.y) : [0, 1, 0];
  const target = oriented ? position && minus(position, spun(unit(pose.z) ?? pose.z)) : middle;
  const { lens = plain } = inputs;
  return { lens, position, target, up, oriented, orbit, middle };
}

function framed({ up, orbit }: Settings, position: Vector3, target: Vector3, lens: View) {
  const [x, y, z] = minus(target, position), level = Math.hypot(x, z) > 1e-6 * Math.abs(y) || Math.abs(up[1]) < 1;
  return createCamera({ ...lens, lens: lens.projection, position, target, up: level ? up : turned([0, 0, Math.sign(y)], orbit ?? 0) });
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

function slide({ start, inputs, connected, dx, dy, moved, data: { square } }: Drag, key: Key, along: readonly number[]) {
  const from = start[key];
  if (!dx && !dy || !from || "origin" in from) return {};
  const { orbit, target } = start, way = [dx, -dy, dy], spins = key === "position" && along.length > 1 && (orbit || connected.includes("orbit"));
  const place: [number, number, number] = [...spins ? turned(from, orbit ?? 0, target) : from];
  for (const i of along) place[i] = moved(place[i], way[i], square / pitch);
  const put = spins ? tidy(turned(place, -(inputs.orbit ?? orbit ?? 0), target), square) : place;
  return key === "position" ? { position: put } : { target: put };
}

function orbit({ start, inputs, connected, dx, dy }: Omit<Drag, "data">) {
  const { position, target, up } = settingsOf(start, connected);
  if (!dx && !dy || !position || !target) return {};
  const offset = minus(position, target), distance = Math.hypot(...offset);
  const level = aim(origo, up, [0, 0, -1]);
  if (!distance || !level) return {};
  const { right, up: ahead } = level;
  const azimuth = Math.atan2(dot(offset, right), dot(offset, ahead)) - dx * Math.PI / width;
  const limit = 89.5 * Math.PI / 180;
  const height = clamp(Math.asin(clamp(dot(offset, up) / distance, -1, 1)) + dy * Math.PI / 2 / glass, -limit, limit);
  const flat = distance * Math.cos(height);
  const place = three(i =>
    target[i] + flat * (Math.sin(azimuth) * right[i] + Math.cos(azimuth) * ahead[i]) + distance * Math.sin(height) * up[i]);
  return { position: tidy(turned(place, -(inputs.orbit ?? start.orbit ?? 0), target), distance / 10) };
}

function body(p: Tools, x: number, y: number, heading: Vector2, driven: boolean) {
  const turn = (ahead: number, side: number): Vector2 => [
    x + heading[0] * ahead - heading[1] * side, y + heading[1] * ahead + heading[0] * side,
  ];
  const slab = (a: number, b: number, w: number) => gp.trail([turn(a, -w), turn(b, -w), turn(b, w), turn(a, w)], true);
  if (driven) {
    p.driven(slab(4, 13, 4.5));
    p.driven(slab(-8, 4.5, 8));
    return p.draw.circle(...turn(-1.5, 0), 2.6, { fill: instruments.mint });
  }
  y += 1.6;
  p.draw.path(slab(-7.6, 10, 5) + slab(-7.6, 5, 7), { fill: "#0b101360" });
  y -= 1.6;
  p.draw.path(slab(4, 13, 4.5), { fill: "#30383b", stroke: "#0c1012", strokeWidth: 1.4 });
  p.draw.path(slab(-8, 4.5, 8), { fill: "#41494c", stroke: "#0c1012", strokeWidth: 1.6 });
  for (const a of [7, 9, 11]) p.line(...turn(a, -4), ...turn(a, 4), "#909da0", 0.9);
  p.line(...turn(13, -4), ...turn(13, 4), instruments.ivory, 1.6);
  p.draw.circle(...turn(-1.5, 0), 2.6, { fill: "#8f999c" });
}

function puck(p: Tools, x: number, y: number, driven: boolean) {
  const ink = p.bead(x, y, 9, driven);
  if (!driven) p.draw.circle(x, y, 5.6, { fill: "#fbf9ef", stroke: "#0c1012", strokeWidth: 0.8 });
  p.plus(x, y, driven ? ink : instruments.axisInk[0], 4);
}

function rider(p: Tools, x: number, y: number, key: Key, driven: boolean) {
  const { draw, line } = p, ink = p.handle(x - 13, y - 7, 26, 14, 3, driven);
  line(x - 10.5, y, x - 6, y, ink, 1.4);
  line(x + 6, y, x + 10.5, y, ink, 1.4);
  if (key === "position") draw.circle(x, y, 3.2, { stroke: ink, strokeWidth: 1.4 });
  else p.plus(x, y, ink, 3.4);
}

function table(settings: Settings, camera: Camera | null, face: Scaled, connected: readonly string[]) {
  const { square, shown, squares } = steady(face, instruments.ruling(face.config.square, needed(settings.position, settings.oriented ? null : settings.target))), scale = pitch / shown, center = [plan / 2, half], end = reach * pitch;
  const px = (n: number) => gp.round(clamp(n * scale, -end, end));
  const sheet = instruments.face(width, board, p => {
    const { draw, path, text, line } = p;
    for (const [x, w, columns] of [[0, plan, true], [heights, rail, false]] as const) {
      p.opening(x, 0, w, board, { fill: "#f6f3e6" });
      let grid = "";
      for (let i = 1; i < center[0] / pitch; i++) for (const side of [-i, i]) {
        if (i < half / pitch) grid += `M${x + 1.5} ${half + side * pitch}h${w - 3}`;
        if (columns) grid += `M${center[0] + side * pitch} 1.5v${board - 3}`;
      }
      path(grid, "#b9cbc6", 0.8);
    }
    const [x, y, z] = instruments.axisInk;
    line(2, half, plan - 2, half, x, 1.2);
    line(center[0], 2, center[0], board - 2, z, 1.2);
    line(heights + 2, half, width - 2, half, y, 1.2);
    text("X", plan - 9, half - 5, x, 12);
    text("Z", center[0] + 8, board - 6, z, 12);
    text("Y", heights + rail / 2, 15, y, 12);
    if (camera) {
      const { eye, right, forward, distance, height, frame, angle } = camera;
      const depth = settings.oriented ? Math.min(camera.far, 20 * square) : distance;
      const wide = height * frame[0] / frame[1] / 2 * (angle ? depth / distance : 1);
      const on = (depth: number, side: number, i: number) => (eye[i] + forward[i] * depth + right[i] * side) * scale;
      const at = (depth: number, side: number): Vector2 => [center[0] + on(depth, side, 0), center[1] + on(depth, side, 2)];
      const start = angle ? 0 : wide;
      const field = crop([at(0, -start), at(depth, -wide), at(depth, wide), at(0, start)], box(2, 2, plan - 4, board - 4));
      if (field.length > 2) draw.path(gp.trail(field, true), { fill: "#23877330", stroke: "#237a68", strokeWidth: 1.2 });
    }
    for (let i = -reach; i <= reach; i++) {
      const y = half + i * pitch, span = i % reach ? 2 : 4;
      line(heights + 3, y, heights + 3 + span, y, "#526763", 1);
      line(width - 3, y, width - 3 - span, y, "#526763", 1);
    }
    path(`M${plan - 9 - pitch} ${board - 15}v6h${pitch}v-6`, instruments.legend, 1.5);
    text(instruments.markText(square), plan - 9, board - 19, instruments.legend, 12, "end");
    for (const at of Object.values(rods)) p.rod(at, 6, at, board - 6, 4);
    for (const [x, w] of [[0, plan], [heights, rail]]) p.lip(x, 0, w, board);
  });
  const panel = gp.div().sizeFull().relative().child(sheet);
  const handle = (x: number, y: number, key: Key, action: string, paint: (p: Tools, middle: number, driven: boolean) => void) => {
    const free = !connected.includes(key), part = instruments.face(grip + 8, grip + 8, p => paint(p, grip / 2 + 4, !free))
      .absolute().left(-4).top(-4).size(grip + 8);
    panel.child(instruments.grip([x, y], free && action, { square }, grip).child(part));
  };
  const flat = camera ? Math.hypot(camera.forward[0], camera.forward[2]) : 0;
  const heading: Vector2 = !camera ? [0, -1] : flat > 1e-6 ? [camera.forward[0] / flat, camera.forward[2] / flat] : [camera.up[0], camera.up[2]];
  for (const key of [...places].reverse()) {
    const place = key === "target" ? settings.middle : settings[key];
    if (!place || (settings.oriented && key === "target" && !settings.orbit)) continue;
    const name = titles[key];
    handle(center[0] + px(place[0]), center[1] + px(place[2]), key, "move" + name,
      (p, c, driven) => key === "position" ? body(p, c, c, heading, driven) : puck(p, c, c, driven));
    handle(rods[key], half - px(place[1]), key, "raise" + name, (p, c, driven) => rider(p, c, c, key, driven));
  }
  panel.child(instruments.zoomBed(square, squares).left(5).top(5));
  const slot = ui.fixed(width, board, panel);
  return Object.entries(jacks).reduce<Press>((part, [key, y]) => ui.ports(part, { input: key, at: y / board }), slot);
}

function readout(settings: Settings) {
  const { position, target } = settings;
  const distance = position && target ? Math.hypot(...minus(position, target)) : null;
  const display = instruments.face(width, 34, p => {
    const { low, mint } = instruments, { lens } = settings, flat = lens?.projection !== "Perspective", size = !lens || lensFault({ ...lens, lens: lens.projection }) ? null : flat ? lens.height : lens.angle;
    p.well(0, 0, width, 34);
    p.number(size, { x: 12, y: 17, width: 90, align: "start", size: 14, digits: 5, ...(size === null ? {} : flat ? { label: "Ortho" } : { unit: "°" }) });
    if (settings.oriented) return p.text("Free aim", width - 12, 22, mint, 14, "end", 82);
    p.text("To target", width - 158, 22, low, 12, "start");
    p.number(distance, { x: width - 94, y: 17, width: 82, size: 14, digits: 5 });
  });
  return ui.ports(ui.fixed(width, 34, display), { input: "lens" });
}

export default node({
  name: "Camera",
  description: "Aim at a target or follow a 3D transform. Connect a Lens to change the view",
  tags: ["aim", "look at", "view", "perspective", "eye", "target", "orthographic", "isometric", "dolly", "projection", "frame", "lens", "field of view", "fov", "3d",
    "scene", "orbit", "fly around", "turntable", "aspect"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 5.5h9v7.5h-9zM10.5 9.2l6-4v8.1l-6-4"/>
  </svg>`,
  types: {} as { data: Record<`${"move" | "raise"}${typeof titles[Key]}`, Drag["data"]> },
  settings: { square: setting(number(), 200, "", { check: squareRule }) },
  inputs: {
    position: input(union(vector(3), transform(3)), three(i => stand.position[i]), "Where the camera stands, or a transform for it to follow."),
    target: input(vector(3), three(i => stand.target[i]), "The point it looks at."),
    orbit: input(number({ unit: "°" }), 0, "How far it has gone around its target, in degrees."),
    lens: input(optional(lensShape), null, "How the camera sees, from Lens, instead of a plain view."),
  },
  outputs: { camera: output(cameraShape, "The camera, for Render.") },
  execute(given) {
    const settings = settingsOf(given, keysOf(given).filter(name => typeOf(name))), { position, target, lens } = settings;
    return position && target && lens ? { camera: framed(settings, position, target, lens) } : null;
  },
  actions: {
    orbit: event => orbit(event),
    movePosition: event => slide(event, "position", [0, 2]), raisePosition: event => slide(event, "position", [1]),
    moveTarget: event => slide(event, "target", [0, 2]), raiseTarget: event => slide(event, "target", [1]),
  },
  display(context) {
    const { ports, error } = context, connected = keysOf(ports).filter(key => ports[key].connected);
    const settings = settingsOf({ ...instruments.samples(context, keysOf(ports)), lens: ports.lens.connected ? ports.lens.value : undefined }, connected);
    const camera = context.outputs.camera, driven = connected.includes("position");

    const view = instruments.face(width, glass, p => {
      const tools = finder(p, camera, { width, height: glass });
      if (!tools) return error ? instruments.complain(p, error) : undefined;
      const [x, y] = [width / 2, glass / 2], { target } = settings, ink = driven ? instruments.mint : instruments.amber;
      const plumb = !settings.oriented && !!target?.[1] && tools.sight(target, [target[0], 0, target[2]]);
      if (plumb) p.line(...plumb[0], ...plumb[1], ink + "90", 1.2);
      p.path(`M${x - 8} ${y}h5M${x + 3} ${y}h5M${x} ${y - 8}v5M${x} ${y + 3}v5`, ink, 1.6);
    });
    return [
      ui.column([
        ui.ports(ui.fixed(width, glass, view.onDrag(camera && !driven && ui.action("orbit"), { follows: true })), { output: "camera" }),
        readout(settings),
        table(settings, camera, context, connected),
        ui.number("orbit", { step: 1 }),
      ], { gap: "tight" }),
    ];
  },
});
