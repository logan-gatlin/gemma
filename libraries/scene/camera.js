import { clamp, gp, input, instruments, number, output, transform, ui, union, vector, vectors } from "@gemma/core";
import { squareRule } from "@gemma/graphics/board.js";
import { crop } from "./clipping.js";
import { box, finder, finderSize } from "./panels.js";
import { aim, cameraShape, createCamera, lenses, lensFault, lensShape, optics, stand } from "./view.js";

const { dot, minus, unit } = vectors;
const places = ["position", "target"], plain = { projection: lenses[0], ...optics };
const { width, height: glass } = finderSize;
const board = 168, rail = 66, heights = width - rail, plan = heights - 6, half = board / 2, pitch = 14, reach = 5;
const titles = { position: "Position", target: "Target" }, jacks = { position: 18, target: 18 + instruments.jack };
const rods = { position: heights + 18, target: heights + 48 }, grip = 28;

function settingsOf(inputs, connected) {
  const { position: given, orbit, target: middle } = inputs, pose = given?.origin ? given : null;
  const oriented = !!pose && !connected.includes("target"), spun = (vector, around) => orbit ? turned(vector, orbit, around) : vector;
  const known = given && Number.isFinite(orbit) && (!orbit || middle), position = known ? spun(pose ? pose.origin : given, middle) : null;
  const up = pose && known ? spun(pose.y) : [0, 1, 0];
  const target = oriented ? position && minus(position, spun(unit(pose.z) ?? pose.z)) : middle;
  const lens = connected.includes("lens") ? inputs.lens : plain;
  return { ...lens, lens: lens?.projection, position, target, up, oriented, orbit, middle };
}

function framed(settings) {
  const { position, target, up, orbit } = settings, [x, y, z] = minus(target, position);
  return createCamera(Math.hypot(x, z) > 1e-6 * Math.abs(y) || Math.abs(up[1]) < 1 ? settings : { ...settings, up: turned([0, 0, Math.sign(y)], orbit) });
}

function turned([x, y, z], degrees, middle = [0, 0, 0]) {
  const a = degrees * Math.PI / 180, dx = x - middle[0], dz = z - middle[2];
  return [middle[0] + dx * Math.cos(a) + dz * Math.sin(a), y, middle[2] + dz * Math.cos(a) - dx * Math.sin(a)];
}

const needed = (...points) => Math.max(...points.flat().map(Math.abs)) / reach;
const ruled = (square, { position, target, oriented }) => instruments.ruling(square, needed(position, oriented ? null : target));

const tidy = (place, square) => {
  const snap = 10 ** (Math.floor(Math.log10(square)) - 2);
  return place.map(n => Number((Math.round(n / snap) * snap).toPrecision(10)));
};

function slide(key, along) {
  return ({ start, inputs, now, connected, dx, dy, moved }) => {
    if (!dx && !dy) return {};
    const { square } = ruled(start.square, settingsOf(inputs, connected)), way = [dx, -dy, dy];
    const { orbit, target } = inputs, spins = key === "position" && along.length > 1 && (orbit || connected.includes("orbit"));
    const place = spins ? turned(start[key], orbit, target) : [...start[key]];
    for (const i of along) place[i] = moved(place[i], way[i], square / pitch);
    return { [key]: spins ? tidy(turned(place, -(now().orbit ?? orbit), target), square) : place, square: instruments.ruling(square, needed(place)).square };
  };
}

function orbit({ inputs, now, connected, dx, dy }) {
  const { position, target, up } = settingsOf(inputs, connected);
  if (!dx && !dy || !target) return {};
  const offset = minus(position, target), distance = Math.hypot(...offset);
  if (!distance) return {};
  const { right, up: ahead } = aim([0, 0, 0], up, [0, 0, -1]);
  const azimuth = Math.atan2(dot(offset, right), dot(offset, ahead)) - dx * Math.PI / width;
  const limit = 89.5 * Math.PI / 180;
  const height = clamp(Math.asin(clamp(dot(offset, up) / distance, -1, 1)) + dy * Math.PI / 2 / glass, -limit, limit);
  const flat = distance * Math.cos(height);
  const place = target.map((n, i) =>
    n + flat * (Math.sin(azimuth) * right[i] + Math.cos(azimuth) * ahead[i]) + distance * Math.sin(height) * up[i]);
  return { position: tidy(turned(place, -(now().orbit ?? inputs.orbit), target), distance / 10) };
}

function body(p, x, y, heading, driven) {
  const turn = (ahead, side) => [
    x + heading[0] * ahead - heading[1] * side, y + heading[1] * ahead + heading[0] * side,
  ];
  const slab = (a, b, w) => gp.trail([turn(a, -w), turn(b, -w), turn(b, w), turn(a, w)], true);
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

function puck(p, x, y, driven) {
  const ink = p.bead(x, y, 9, driven);
  if (!driven) p.draw.circle(x, y, 5.6, { fill: "#fbf9ef", stroke: "#0c1012", strokeWidth: 0.8 });
  p.plus(x, y, driven ? ink : instruments.axisInk[0], 4);
}

function rider(p, x, y, key, driven) {
  const { draw, line } = p, ink = p.handle(x - 13, y - 7, 26, 14, 3, driven);
  line(x - 10.5, y, x - 6, y, ink, 1.4);
  line(x + 6, y, x + 10.5, y, ink, 1.4);
  if (key === "position") draw.circle(x, y, 3.2, { stroke: ink, strokeWidth: 1.4 });
  else p.plus(x, y, ink, 3.4);
}

function table(settings, camera, config, connected) {
  const { square, squares } = ruled(config.square, settings), scale = pitch / square, center = [plan / 2, half], end = reach * pitch;
  const px = n => gp.round(clamp(n * scale, -end, end));
  const sheet = instruments.face(width, board, p => {
    const { draw, path, text, line } = p;
    for (const [x, w, columns] of [[0, plan, true], [heights, rail, false]]) {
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
      const at = (depth, side) => [0, 2].map((i, k) =>
        center[k] + (eye[i] + forward[i] * depth + right[i] * side) * scale);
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
  const handle = (x, y, key, action, paint) => {
    const free = !connected.includes(key), part = instruments.face(grip + 8, grip + 8, p => paint(p, grip / 2 + 4, !free))
      .absolute().left(-4).top(-4).size(grip + 8);
    panel.child(instruments.grip([x, y], free && action, undefined, grip).child(part));
  };
  const flat = camera && Math.hypot(camera.forward[0], camera.forward[2]);
  const heading = flat > 1e-6 ? [camera.forward[0] / flat, camera.forward[2] / flat] : camera ? [camera.up[0], camera.up[2]] : [0, -1];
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
  return Object.entries(jacks).reduce((part, [key, y]) => ui.ports(part, { input: key, at: y / board }), slot);
}

function readout(settings) {
  const { position, target } = settings;
  const distance = position && target ? Math.hypot(...minus(position, target)) : null;
  const display = instruments.face(width, 34, p => {
    const { low, mint } = instruments, flat = settings.lens !== "Perspective", size = lensFault(settings) ? null : flat ? settings.height : settings.angle;
    p.well(0, 0, width, 34);
    p.number(size, { x: 12, y: 17, width: 90, align: "start", size: 14, digits: 5, ...(size === null ? {} : flat ? { label: "Ortho" } : { unit: "°" }) });
    if (settings.oriented) return p.text("Free aim", width - 12, 22, mint, 14, "end", 82);
    p.text("To target", width - 158, 22, low, 12, "start");
    p.number(distance, { x: width - 94, y: 17, width: 82, size: 14, digits: 5 });
  });
  return ui.ports(ui.fixed(width, 34, display), { input: "lens" });
}

export default {
  name: "Camera",
  description: "Aim at a target or follow a 3D transform. Connect a Lens to change the view",
  tags: ["aim", "look at", "view", "eye", "target", "perspective", "orthographic", "projection", "lens",
    "field of view", "fov", "3d", "scene", "orbit", "fly around", "turntable", "frame", "aspect"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 5.5h9v7.5h-9zM10.5 9.2l6-4v8.1l-6-4"/>
  </svg>`,
  inputs: ({ config }) => ({
    position: input(union(vector(3), transform(3)), config.position, "Where the camera stands, or a transform for it to follow."),
    target: input(vector(3), config.target, "The point it looks at."),
    orbit: input(number(), 0, "How far it has gone around its target, in degrees."),
    lens: input(lensShape, null, "How the camera sees, from Lens, instead of a plain view.", { role: "override" }),
  }),
  config: { ...stand, square: 200 },
  view: ["square"],
  validate: { position: vector(3), target: vector(3), square: squareRule },
  outputs: { camera: output(cameraShape, "The camera, for Render.") },
  execute({ inputs, connected }) {
    const settings = settingsOf(inputs, connected), { position, target, lens } = settings;
    return position && target && lens ? { camera: framed(settings) } : null;
  },
  actions: {
    orbit,
    movePosition: slide("position", [0, 2]), raisePosition: slide("position", [1]),
    moveTarget: slide("target", [0, 2]), raiseTarget: slide("target", [1]),
  },
  display(context) {
    const { config, ports, error } = context, connected = Object.keys(ports).filter(key => ports[key].connected);
    const inputs = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key)])), settings = settingsOf(inputs, connected);
    const camera = context.outputs.camera, driven = connected.includes("position");

    const view = instruments.face(width, glass, p => {
      const tools = finder(p, camera, { width, height: glass });
      if (!tools) return error && instruments.complain(p, error);
      const [x, y] = [width / 2, glass / 2], { target } = settings, ink = driven ? instruments.mint : instruments.amber;
      const plumb = !settings.oriented && target[1] && tools.sight(target, [target[0], 0, target[2]]);
      if (plumb) p.line(...plumb[0], ...plumb[1], ink + "90", 1.2);
      p.path(`M${x - 8} ${y}h5M${x + 3} ${y}h5M${x} ${y - 8}v5M${x} ${y + 3}v5`, ink, 1.6);
    });
    return [
      ui.column([
        ui.ports(ui.fixed(width, glass, view.onDrag(camera && !driven && ui.action("orbit"), { follows: true })), { output: "camera" }),
        readout(settings),
        table(settings, camera, config, connected),
        ui.number("orbit", { unit: "°", step: 1 }),
      ], { gap: "tight" }),
    ];
  },
};
