import { clamp, gp, input, instruments, role, transform, ui, union, vector, vectors } from "@gemma/core";
import { box, crop, finder, finderSize } from "./panels.js";
import { aim, cameraFault, cameraShape, createCamera, lenses, lensFault, lensShape, optics, stand } from "./view.js";

const { ink } = instruments, { dot, minus, unit } = vectors;
const places = ["position", "target"], plain = { projection: lenses[0], ...optics };
const { width, height: glass } = finderSize;
const board = 168, rail = 66, heights = width - rail, plan = heights - 6, half = board / 2, throwOf = half - 14;
const titles = { position: "Position", target: "Target" }, jacks = { position: 18, target: 18 + instruments.jack };
const rods = { position: heights + 18, target: heights + 48 }, grip = 28;
const closest = 0.1;


function settingsOf(config, inputs, connected) {
  const read = key => connected.includes(key) ? inputs[key] : config[key];
  const given = read("position"), pose = given?.origin ? given : null;
  const position = pose ? pose.origin : given, up = pose ? pose.y : [0, 1, 0];
  const oriented = !!pose && !connected.includes("target");
  let target = read("target");
  if (oriented) target = minus(position, unit(pose.z) ?? pose.z);
  const lens = connected.includes("lens") ? inputs.lens : plain;
  return { ...lens, lens: lens?.projection, position, target, up, oriented };
}

function fit(settings) {
  const points = settings.oriented ? ["position"] : places;
  return gp.roundUp(Math.max(closest, ...points.flatMap(key => (settings[key] ?? []).map(Math.abs))));
}

function slide(key, along) {
  return ({ start, inputs, connected, dx, dy, moved }) => {
    const settings = settingsOf(start, inputs, connected);
    if (!dx && !dy || key === "target" && settings.oriented || connected.includes(key)) return {};
    const reach = Math.max(start.reach, fit(settings)), place = [...start[key]], way = [dx, -dy, dy];
    for (const i of along) place[i] = moved(place[i], way[i], reach / throwOf);
    return { [key]: place, reach: Math.max(reach, gp.roundUp(Math.max(closest, ...place.map(Math.abs)))) };
  };
}

function zoom(factor) {
  return ({ config, inputs, connected }) => {
    const least = fit(settingsOf(config, inputs, connected));
    return { reach: Math.max(least, gp.roundUp(Math.max(config.reach, least) * factor)) };
  };
}

function orbit({ start, inputs, connected, dx, dy }) {
  if (!dx && !dy || connected.includes("position")) return {};
  const { position, target, up } = settingsOf(start, inputs, connected);
  if (!target) return {};
  const offset = minus(position, target), distance = Math.hypot(...offset);
  if (!distance) return {};
  const { right, up: ahead } = aim([0, 0, 0], up, [0, 0, -1]);
  const azimuth = Math.atan2(dot(offset, right), dot(offset, ahead)) - dx * Math.PI / width;
  const limit = 89.5 * Math.PI / 180;
  const height = clamp(Math.asin(clamp(dot(offset, up) / distance, -1, 1)) + dy * Math.PI / 2 / glass, -limit, limit);
  const flat = distance * Math.cos(height), snap = 10 ** (Math.floor(Math.log10(distance)) - 3);
  return { position: target.map((n, i) => {
    const place = n + flat * (Math.sin(azimuth) * right[i] + Math.cos(azimuth) * ahead[i]) + distance * Math.sin(height) * up[i];
    return Number((Math.round(place / snap) * snap).toPrecision(10));
  }) };
}

const carbon = driven => driven ? gp.linear("#c5cbcc", "#687477") : gp.linear("#596164", "#14191b");
const edging = driven => driven ? "#5a666a" : "#0c1012";

function body(p, x, y, heading, driven) {
  const turn = (ahead, side) => [
    x + heading[0] * ahead - heading[1] * side, y + heading[1] * ahead + heading[0] * side,
  ];
  const slab = (a, b, w) => gp.trail([turn(a, -w), turn(b, -w), turn(b, w), turn(a, w)], true);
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
  if (key === "position") draw.circle(x, y, 3.2, { stroke: light, strokeWidth: 1.4 });
  else p.path(`M${x - 3.6} ${y}h7.2M${x} ${y - 3.6}v7.2`, light, 1.4);
}

function table(settings, camera, config, connected) {
  const least = fit(settings), reach = Math.max(config.reach, least);
  const scale = throwOf / reach, units = gp.roundUp(reach / 5), step = units * scale;
  const center = [plan / 2, half];
  const px = n => gp.round(clamp(n * scale, -throwOf, throwOf));
  const sheet = instruments.face(width, board, p => {
    const { draw, path, text, line } = p;
    for (const [x, w, columns] of [[0, plan, true], [heights, rail, false]]) {
      p.opening(x, 0, w, board, { fill: "#f6f3e6" });
      let grid = "";
      for (let i = 1; i <= center[0] / step; i++) for (const side of [-i, i]) {
        if (i <= half / step) grid += `M${x + 1.5} ${half + side * step}h${w - 3}`;
        if (columns) grid += `M${center[0] + side * step} 1.5v${board - 3}`;
      }
      path(grid, "#b9cbc6", 0.8);
    }
    const [x, y, z] = instruments.axisInk;
    line(2, half, plan - 2, half, x, 1.2);
    line(center[0], 2, center[0], board - 2, z, 1.2);
    line(heights + 2, half, width - 2, half, y, 1.2);
    text(plan - 9, half - 5, "X", x, 12);
    text(center[0] + 8, board - 6, "Z", z, 12);
    text(heights + rail / 2, 15, "Y", y, 12);
    if (camera) {
      const { eye, right, forward, distance, height, frame, angle } = camera;
      const depth = settings.oriented ? Math.min(camera.far, reach * 4) : distance;
      const wide = height * frame[0] / frame[1] / 2 * (angle ? depth / distance : 1);
      const at = (depth, side) => [0, 2].map((i, k) =>
        center[k] + (eye[i] + forward[i] * depth + right[i] * side) * scale);
      const start = angle ? 0 : wide;
      const field = crop([at(0, -start), at(depth, -wide), at(depth, wide), at(0, start)], box(2, 2, plan - 4, board - 4));
      if (field.length > 2) draw.path(gp.trail(field, true), { fill: "#23877330", stroke: "#237a68", strokeWidth: 1.2 });
    }
    for (let i = -4; i <= 4; i++) {
      const y = half + i * throwOf / 4, span = i % 2 ? 2 : 4;
      line(heights + 3, y, heights + 3 + span, y, "#526763", 1);
      line(width - 3, y, width - 3 - span, y, "#526763", 1);
    }
    const scaleEnd = plan - 9;
    path(`M${scaleEnd - step} ${board - 15}v6h${step}v-6`, instruments.legend, 1.5);
    text(scaleEnd - step / 2, board - 19, instruments.formatNumber("default", units).text, instruments.legend, 12);
    for (const at of Object.values(rods)) p.rod(at, 6, at, board - 6, 4);
    for (const [x, w] of [[0, plan], [heights, rail]]) p.lip(x, 0, w, board);
  });
  const panel = gp.div().sizeFull().relative().child(sheet);
  const handle = (x, y, key, action, paint) => {
    const free = !connected.includes(key);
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
    handle(center[0] + px(place[0]), center[1] + px(place[2]), key, "move" + name,
      (p, c, driven) => key === "position" ? body(p, c, c, heading, driven) : puck(p, c, c, driven));
    handle(rods[key], half - px(place[1]), key, "raise" + name, (p, c, driven) => rider(p, c, c, key, driven));
  }
  [["wider", -1, true], ["closer", 1, reach > least]].forEach(([action, sign, free], i) => {
    const key = instruments.face(20, 20, p => {
      p.draw.rect(0, 0, 20, 20, { radius: 4, fill: "#767c7b" });
      p.draw.rect(0.5, 0.5, 19, 17.5, { radius: 3.5, fill: gp.linear("#fffef8", "#d3d4cd") });
      instruments.magnifier(p.draw, 9, 8.2, sign > 0, free ? ink : "#a7adab");
    });
    panel.child(gp.div().absolute().left(6).top(28 - i * 22).size(20).child(key)
      .cursor(free ? "pointer" : "OperationNotAllowed").onPress(ui.action(action)));
  });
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
    if (settings.oriented) return p.text(width - 12, 22, "Free aim", mint, 14, "end", 82);
    p.text(width - 158, 22, "To target", low, 12, "start");
    p.number(distance, { x: width - 94, y: 17, width: 82, size: 14, digits: 5 });
  });
  return ui.ports(ui.fixed(width, 34, display), { input: "lens" });
}

export default {
  name: "Camera",
  description: "Aim at a target or follow a 3D transform. Connect a Lens to change the view",
  tags: ["aim", "look at", "view", "eye", "target", "perspective", "orthographic", "projection", "lens",
    "field of view", "fov", "3d", "scene", "orbit", "frame", "aspect"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 5.5h9v7.5h-9zM10.5 9.2l6-4v8.1l-6-4"/>
  </svg>`,
  inputs: ({ config }) => ({
    position: input(union(vector(3), transform(3)), config.position, "Where the camera stands, or a transform for it to follow."),
    target: input(vector(3), config.target, "The point it looks at."),
    lens: [role("override", lensShape), "How the camera sees, from Lens, instead of a plain view."],
  }),
  config: { ...stand, reach: 1000 },
  view: ["reach"],
  validate: { position: vector(3), target: vector(3), reach: n => Number.isFinite(n) && n > 0 },
  outputs: { camera: [cameraShape, "The camera, for Render."] },
  execute({ inputs, config, connected }) {
    const camera = createCamera(settingsOf(config, inputs, connected));
    return camera && { camera };
  },
  actions: {
    orbit,
    movePosition: slide("position", [0, 2]), raisePosition: slide("position", [1]),
    moveTarget: slide("target", [0, 2]), raiseTarget: slide("target", [1]),
    wider: zoom(1.5), closer: zoom(1 / 3),
  },
  display(context) {
    const { config, ports } = context;
    const connected = Object.keys(ports).filter(key => ports[key].connected);
    const inputs = Object.fromEntries(connected.map(key => [key, ports[key].value]));
    const settings = settingsOf(config, inputs, connected);
    const camera = createCamera(settings), fault = Object.values(inputs).includes(null) ? undefined : cameraFault(settings);

    const view = instruments.face(width, glass, p => {
      const tools = finder(p, camera, { width, height: glass, fault });
      if (!tools) return;
      const [x, y] = [width / 2, glass / 2], { target } = settings;
      const plumb = !settings.oriented && target[1] && tools.sight(target, [target[0], 0, target[2]]);
      if (plumb) p.line(...plumb[0], ...plumb[1], instruments.amber + "90", 1.2);
      p.path(`M${x - 8} ${y}h5M${x + 3} ${y}h5M${x} ${y - 8}v5M${x} ${y + 3}v5`, instruments.amber, 1.6);
    });
    const turned = connected.includes("position");
    if (turned || !camera) view.cursor("OperationNotAllowed").onPress(ui.action("orbit"));
    else view.cursor("grab").onDrag(ui.action("orbit"));

    return [
      ui.column([
        ui.ports(ui.fixed(width, glass, view), { output: "camera" }),
        readout(settings),
        table(settings, camera, config, connected),
      ], { gap: "tight" }),
    ];
  },
};
