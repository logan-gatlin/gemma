import { choice, gp, input, instruments, number, role, transform, ui, union, vector } from "@gemma/core";
import { box, caption, crop, finder, finderSize, legend, nice, polyline } from "./panels.js";
import { aim, cameraFault, cameraShape, createCamera, lenses, lensFault, lensShape, optics, validClip, validFrame } from "./view.js";

const { ink } = instruments;
const axes = ["x", "y", "z"], places = ["eye", "target"];
const width = 304, glass = finderSize.height;
const board = 168, plan = 64, heights = plan + board + 6, rail = width - heights, half = board / 2, throwOf = half - 14;
const titles = { eye: "Eye", target: "Target", up: "Up" }, jacks = { eye: 18, target: 59 };
const rods = { eye: heights + 18, target: heights + 48 }, grip = 28;
const closest = 0.001;

const clamp = (n, min, max) => Math.max(min, Math.min(max, n));
const isSet = (connected, key, i) => !connected.includes(key) && !connected.includes(key + "." + axes[i]);
const isFree = (connected, key, along) => along.some(i => isSet(connected, key, i));

const legacy = new Set(["angle", "height", "up", ...Object.keys(titles).flatMap(key => axes.map(axis => key + "." + axis))]);

function settingsOf(config, inputs, connected) {
  const read = key => connected.includes(key) ? inputs[key] : config[key];
  const component = (key, value) => {
    if (!value) return null;
    const parts = value.map((n, i) => {
      const name = key + "." + axes[i];
      return connected.includes(name) ? inputs[name] : n;
    });
    return parts.some(n => n == null) ? null : parts;
  };
  const position = read("eye"), pose = position?.origin ? position : null;
  const eye = component("eye", pose ? pose.origin : position);
  const up = component("up", pose ? pose.y : read("up"));
  const oriented = !!pose && !connected.some(key => key === "target" || key.startsWith("target."));
  let target = component("target", read("target"));
  if (oriented) {
    const length = Math.hypot(...pose.z);
    target = length && eye ? eye.map((n, i) => n - pose.z[i] / length) : null;
  }
  const lens = read("lens");
  const optical = lens?.projection ? { ...lens, lens: lens.projection }
    : { ...config, lens, angle: read("angle"), height: read("height") };
  return { ...optical, eye, target, up, oriented };
}

function fit(settings) {
  const points = settings.oriented ? ["eye"] : places;
  return nice(Math.max(closest, ...points.flatMap(key => (settings[key] ?? []).map(Math.abs))));
}

function slide(key, along) {
  return ({ start, inputs, connected, dx, dy }) => {
    const settings = settingsOf(start, inputs, connected);
    if ((key === "target" && settings.oriented) || !isFree(connected, key, along)) return {};
    const reach = Math.max(start.reach, fit(settings)), snap = reach / 200;
    const move = { 0: dx, 1: -dy, 2: dy }, place = [...start[key]];
    for (const i of along) {
      if (!isSet(connected, key, i)) continue;
      const moved = place[i] + move[i] * grip * reach / throwOf;
      place[i] = Number((Math.round(moved / snap) * snap).toPrecision(10));
    }
    return { [key]: place, reach: Math.max(reach, nice(Math.max(closest, ...place.map(Math.abs)))) };
  };
}

function zoom(factor) {
  return ({ config, inputs, connected }) => {
    const least = fit(settingsOf(config, inputs, connected));
    return { reach: Math.max(least, nice(Math.max(config.reach, least) * factor)) };
  };
}

function orbit({ start, inputs, connected, dx, dy }) {
  if (connected.some(key => key.startsWith("eye"))) return {};
  const { eye, target, up } = settingsOf(start, inputs, connected);
  if (!target || !up) return {};
  const offset = eye.map((n, i) => n - target[i]);
  const distance = Math.hypot(...offset);
  if (!distance) return {};
  const pole = Math.hypot(...up) ? up.map(n => n / Math.hypot(...up)) : [0, 1, 0];
  const frame = aim([0, 0, 0], pole, [0, 0, -1]), { right, up: ahead } = frame;
  const along = axis => offset.reduce((sum, n, i) => sum + n * axis[i], 0);
  const azimuth = Math.atan2(along(right), along(ahead)) - dx * Math.PI;
  const limit = 89.5 * Math.PI / 180;
  const height = clamp(Math.asin(clamp(along(pole) / distance, -1, 1)) + dy * Math.PI / 2, -limit, limit);
  const flat = distance * Math.cos(height), snap = 10 ** (Math.floor(Math.log10(distance)) - 3);
  return { eye: target.map((n, i) => {
    const place = n + flat * (Math.sin(azimuth) * right[i] + Math.cos(azimuth) * ahead[i]) + distance * Math.sin(height) * pole[i];
    return Number((Math.round(place / snap) * snap).toPrecision(10));
  }) };
}

const carbon = driven => driven ? gp.linear("#c5cbcc", "#687477") : gp.linear("#596164", "#14191b");
const edging = driven => driven ? "#5a666a" : "#0c1012";

function body(p, x, y, heading, driven) {
  const turn = (ahead, side) => [
    x + heading[0] * ahead - heading[1] * side, y + heading[1] * ahead + heading[0] * side,
  ];
  const slab = (a, b, w) => polyline([turn(a, -w), turn(b, -w), turn(b, w), turn(a, w)]) + "Z";
  y += 1.6;
  p.draw.path(slab(-7.6, 10, 5) + slab(-7.6, 5, 7), { fill: "#0b101360" });
  y -= 1.6;
  p.draw.path(slab(4, 13, 4.5), { fill: driven ? "#7d888b" : "#30383b", stroke: edging(driven), strokeWidth: 1.4 });
  p.draw.path(slab(-8, 4.5, 8), { fill: driven ? "#a3adaf" : "#41494c", stroke: edging(driven), strokeWidth: 1.6 });
  for (const a of [7, 9, 11]) p.line(...turn(a, -4), ...turn(a, 4), "#909da0", 0.9);
  p.line(...turn(13, -4), ...turn(13, 4), driven ? "#d5dcdd" : instruments.ivory, 1.6);
  p.draw.circle(...turn(-1.5, 0), 2.6, { fill: driven ? "#c3cbcd" : "#8f999c" });
}

function puck(p, x, y, driven) {
  const { draw, line } = p;
  draw.circle(x, y, 9, { fill: carbon(driven), stroke: edging(driven), strokeWidth: 0.8, shadow: p.cast(1.6) });
  draw.circle(x, y, 5.6, { fill: "#fbf9ef", stroke: edging(driven), strokeWidth: 0.8 });
  const color = driven ? "#5a666a" : "#bf2f22";
  line(x - 5, y, x + 5, y, color, 1.2);
  line(x, y - 5, x, y + 5, color, 1.2);
}

function rider(p, x, y, key, driven) {
  const { draw, line } = p, light = driven ? "#eef2f2" : instruments.ivory;
  draw.rect(x - 13, y - 7, 26, 14, { radius: 3, fill: carbon(driven), stroke: edging(driven), strokeWidth: 0.8, shadow: p.cast(1.6) });
  line(x - 12, y, x - 6, y, light, 1.4);
  line(x + 6, y, x + 12, y, light, 1.4);
  if (key === "eye") draw.circle(x, y, 3.2, { stroke: light, strokeWidth: 1.4 });
  else p.path(`M${x - 3.6} ${y}h7.2M${x} ${y - 3.6}v7.2`, light, 1.4);
}

function table(settings, camera, config, connected) {
  const least = fit(settings), reach = Math.max(config.reach, least);
  const scale = throwOf / reach, units = nice(reach / 5), step = units * scale;
  const center = [plan + half, half];
  const px = n => Math.round(100 * clamp(n * scale, -throwOf, throwOf)) / 100;
  const sheet = instruments.face(width, board, p => {
    const { draw, path, text, line } = p;
    const left = (plan - 6 - step) / 2;
    path(`M${left} 101v6h${step}v-6`, legend, 1.5);
    text(29, 124, instruments.formatNumber("default", units, { compact: true }).text + " / div", legend, 12, "middle", 58);
    for (const [x, w, columns] of [[plan, board, true], [heights, rail, false]]) {
      p.opening(x, 0, w, board, { fill: "#f6f3e6" });
      let grid = "";
      for (let i = -Math.floor(half / step); i <= half / step; i++) {
        if (!i) continue;
        grid += `M${x + 1.5} ${half + i * step}h${w - 3}`;
        if (columns) grid += `M${center[0] + i * step} 1.5v${board - 3}`;
      }
      path(grid, "#b9cbc6", 0.8);
    }
    const [x, y, z] = ["#a53527", "#17623a", "#19538e"];
    line(plan + 2, half, plan + board - 2, half, x, 1.2);
    line(center[0], 2, center[0], board - 2, z, 1.2);
    line(heights + 2, half, width - 2, half, y, 1.2);
    text(plan + board - 9, half - 5, "X", x, 12);
    text(center[0] + 8, board - 6, "Z", z, 12);
    text(heights + rail / 2, 15, "Y", y, 12);
    if (camera) {
      const { eye, right, forward, distance, height, frame, angle } = camera;
      const depth = settings.oriented ? Math.min(camera.far, reach * 4) : distance;
      const wide = height * frame[0] / frame[1] / 2 * (angle ? depth / distance : 1);
      const at = (depth, side) => [0, 2].map((i, k) =>
        center[k] + (eye[i] + forward[i] * depth + right[i] * side) * scale);
      const start = angle ? 0 : wide;
      const field = crop([at(0, -start), at(depth, -wide), at(depth, wide), at(0, start)], box(plan + 2, 2, board - 4, board - 4));
      if (field.length > 2) draw.path(polyline(field) + "Z", { fill: "#23877330", stroke: "#237a68", strokeWidth: 1.2 });
    }
    for (let i = -4; i <= 4; i++) {
      const y = half + i * throwOf / 4, span = i % 2 ? 2 : 4;
      line(heights + 3, y, heights + 3 + span, y, "#526763", 1);
      line(width - 3, y, width - 3 - span, y, "#526763", 1);
    }
    for (const at of Object.values(rods)) p.rod(at, 6, at, board - 6, 4);
    for (const [x, w] of [[plan, board], [heights, rail]]) p.lip(x, 0, w, board);
  });
  const panel = gp.div().sizeFull().relative().child(sheet);
  for (const [key, y] of Object.entries(jacks)) panel.child(caption(key === "eye" ? "Position" : "Target", y));
  const handle = (x, y, along, key, action, paint) => {
    const free = isFree(connected, key, along);
    const part = instruments.face(grip + 8, grip + 8, p => paint(p, grip / 2 + 4, !free))
      .absolute().left(-4).top(-4).size(grip + 8);
    const target = gp.div().absolute().left(x - grip / 2).top(y - grip / 2).size(grip).child(part);
    if (free) target.cursor("grab").onDrag(ui.action(action));
    else target.cursor("OperationNotAllowed").onPress(ui.action(action));
    panel.child(target);
  };
  const flat = camera && Math.hypot(camera.forward[0], camera.forward[2]);
  const heading = flat > 1e-6 ? [camera.forward[0] / flat, camera.forward[2] / flat] : [0, -1];
  for (const key of [...places].reverse()) {
    const place = settings[key];
    if (!place || (settings.oriented && key === "target")) continue;
    const name = titles[key];
    handle(center[0] + px(place[0]), center[1] + px(place[2]), [0, 2], key, "move" + name,
      (p, c, driven) => key === "eye" ? body(p, c, c, heading, driven) : puck(p, c, c, driven));
    handle(rods[key], half - px(place[1]), [1], key, "raise" + name, (p, c, driven) => rider(p, c, c, key, driven));
  }
  [["wider", -1, true], ["closer", 1, reach > least]].forEach(([action, sign, free], i) => {
    const key = instruments.face(20, 20, p => {
      p.draw.rect(0, 0, 20, 20, { radius: 4, fill: "#767c7b" });
      p.draw.rect(0.5, 0.5, 19, 17.5, { radius: 3.5, fill: gp.linear("#fffef8", "#d3d4cd") });
      p.path(sign > 0 ? "M6 9.2h8M10 5.2v8" : "M6 9.2h8", free ? ink : "#a7adab", 2);
    });
    panel.child(gp.div().absolute().left(6 + i * 26).top(board - 21).size(20).child(key)
      .cursor(free ? "pointer" : "OperationNotAllowed").onPress(ui.action(action)));
  });
  const slot = ui.fixed(width, board, panel);
  return Object.entries(jacks).reduce((part, [key, y]) => ui.ports(part, { input: key, at: y / board }), slot);
}

function readout(settings) {
  const { eye, target } = settings;
  const distance = eye && target ? Math.hypot(...eye.map((n, i) => n - target[i])) : null;
  const display = instruments.face(width, 34, p => {
    const format = n => instruments.formatNumber("default", n, { compact: true, digits: 5 }).text;
    const size = settings.lens === "Perspective" ? format(settings.angle) + "°" : "Ortho " + format(settings.height);
    p.well(0, 0, width, 34);
    p.text(10, 22, "Lens", instruments.low, 12, "start");
    p.text(49, 22, lensFault(settings) ? "—" : size, instruments.mint, 14, "start", 90);
    if (!settings.oriented) p.text(151, 22, "Distance", instruments.low, 12, "start");
    p.text(width - 10, 22, settings.oriented ? "Free aim" : format(distance),
      instruments.mint, 14, "end", 82);
  });
  return ui.ports(ui.fixed(width, 34, display), { input: "lens" });
}

export default {
  name: "Camera",
  description: "Aim at a target or follow a 3D transform. Connect a Lens to change the view.",
  tags: ["aim", "look at", "view", "eye", "target", "up", "perspective", "orthographic", "projection", "lens",
    "field of view", "fov", "3d", "scene", "orbit", "frame", "aspect"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 5.5h9v7.5h-9zM10.5 9.2l6-4v8.1l-6-4"/>
  </svg>`,
  inputs({ config, requested = [] }) {
    return {
      eye: input(union(vector(3), transform(3)), config.eye),
      target: input(vector(3), config.target),
      lens: role("override", union(lensShape, choice(...lenses))),
      ...Object.fromEntries(requested.filter(key => legacy.has(key)).map(key =>
        [key, role("override", key === "up" ? vector(3) : number())])),
    };
  },
  config: { eye: [5, 4, 7], target: [0, 0, 0], up: [0, 1, 0], lens: lenses[0], ...optics, reach: 10 },
  validate: {
    eye: vector(3), target: vector(3), up: vector(3), lens: choice(...lenses),
    frame: validFrame, clip: validClip, reach: n => Number.isFinite(n) && n > 0,
  },
  outputs: { camera: cameraShape },
  execute({ inputs, config, connected }) {
    const camera = createCamera(settingsOf(config, inputs, connected));
    return camera && { camera };
  },
  actions: {
    orbit,
    moveEye: slide("eye", [0, 2]), raiseEye: slide("eye", [1]),
    moveTarget: slide("target", [0, 2]), raiseTarget: slide("target", [1]),
    wider: zoom(1.5), closer: zoom(1 / 3),
  },
  display(context) {
    const { config, ports } = context;
    const connected = Object.keys(ports).filter(key => ports[key].connected);
    const inputs = Object.fromEntries(connected.map(key => [key, ports[key].value]));
    const settings = settingsOf(config, inputs, connected);
    const camera = createCamera(settings), fault = cameraFault(settings);

    const view = instruments.face(width, glass, p => {
      const tools = finder(p, camera, { width, height: glass, fault });
      if (!tools) return;
      const [x, y] = [width / 2, glass / 2], { target } = settings;
      const plumb = !settings.oriented && target[1] && tools.sight(target, [target[0], 0, target[2]]);
      if (plumb) p.line(...plumb[0], ...plumb[1], instruments.amber + "90", 1.2);
      p.path(`M${x - 8} ${y}h5M${x + 3} ${y}h5M${x} ${y - 8}v5M${x} ${y + 3}v5`, instruments.amber, 1.6);
    });
    const turned = connected.some(key => key.startsWith("eye"));
    if (turned || !camera) view.cursor("OperationNotAllowed").onPress(ui.action("orbit"));
    else view.cursor("grab").onDrag(ui.action("orbit"));

    return [
      ui.column([
        ui.ports(ui.fixed(width, glass, view), { output: "camera" }),
        readout(settings),
        table(settings, camera, config, connected),
      ], { gap: "tight" }),
      ...Object.keys(ports).filter(key => legacy.has(key)).map(key =>
        ui.ports(ui.labelValue(key, String(inputs[key] ?? "—")), { input: key })),
    ];
  },
};
