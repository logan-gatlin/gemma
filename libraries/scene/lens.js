import { choice, gp, input, instruments, number, ui, vector } from "@gemma/core";
import { nice } from "./panels.js";
import { lenses, lensShape, optics } from "./view.js";

const least = 1e-6, width = 284, fields = 100, ringWidth = width - fields - 7;
const ordered = ([near, far]) => [Math.max(least, near), Math.max(least * (1 + 1e-9), near * (1 + 1e-9), far)];
const clamp = (n, min, max) => Math.max(min, Math.min(max, n));

function barrel(context, settings) {
  const key = settings.projection === "Orthographic" ? "height" : "angle";
  const active = settings[key], locked = context.ports[key].connected || !settings.projection;
  const ring = instruments.face(ringWidth, 66, p => {
    const { draw, line, text } = p, mid = ringWidth / 2;
    p.opening(0, 0, ringWidth, 66);
    draw.rect(4, 4, ringWidth - 8, 58, { fill: gp.linear("#20292d", "#475157") });
    const angle = key === "angle", step = angle ? 10 : nice(Math.max(0.001, active / 5));
    const index = (active ?? 0) / step;
    for (let i = -14; i <= 14; i++) {
      const tick = Math.floor(index * 5) + i, n = tick * step / 5;
      const a = (tick / 5 - index) * 0.55, x = mid + 75 * Math.sin(a);
      if (Math.abs(a) > 1.45) continue;
      const w = 6.8 * Math.cos(a);
      draw.rect(x - w / 2, 35, w, 24, { fill: gp.linear("#929c9b", "#242c2e", 90) });
      if (n <= 0 || (angle && n >= 180) || active == null) continue;
      line(x, 32, x, tick % 5 ? 29 : 25, instruments.ivory, 1);
      if (!(tick % 5) && Math.abs(a) < 1.05) {
        const label = instruments.formatNumber("default", n, { compact: true, digits: 4 }).text;
        text(x, 21, label + (angle ? "°" : ""), instruments.ivory, 11, "middle", 32);
      }
    }
    draw.path(`M${mid - 5} 3h10l-5 7Z`, { fill: locked ? "#aab4b7" : "#ff6c4e" });
    p.lip(0, 0, ringWidth, 66);
  });
  if (!locked) ring.cursor("ew-resize").onDrag(ui.action("focus", { key }));
  const field = (name, bounds) => ui.ports(instruments.numberFace(context, name,
    { width: fields, height: 33, inlineEntry: true, ...bounds }, (p, r) => {
      p.well(0, 0, fields, 33);
      p.number(r.value, { x: 10, width: fields - 20, size: 15, slots: 1, compact: true, color: r.color,
        unit: name === "angle" ? "°" : "", entry: r.entry });
    }), { input: name });
  return ui.row([ui.column([field("angle", { min: 1, max: 179, step: 1 }),
    field("height", { min: 0.001 })], { gap: "joined" }), ui.fixed(ringWidth, 66, ring)]);
}

function pair(context, key, labels, bounds) {
  return ui.ports(ui.row(labels.map((label, i) => instruments.numberFace(context, key, {
    width: width / 2, height: 34, inlineEntry: true, path: [i], ...bounds[i],
    step: key === "frame" ? 1 : 0.01,
  }, (p, r) => {
    p.well(0, 0, width / 2, 34);
    p.text(10, 22, label, instruments.low, 12, "start");
    p.number(r.value, { x: 55, width: 76, size: 15, slots: 1, compact: true, color: r.color, entry: r.entry });
  })), { gap: "joined" }), { input: key });
}

export default {
  name: "Lens",
  description: "Set projection, framing and clipping for one or more cameras",
  tags: ["camera", "fov", "field of view", "perspective", "orthographic", "near", "far", "frame", "aspect"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7.5"/><circle cx="9" cy="9" r="4.5"/><path d="M6.5 9a2.5 2.5 0 0 1 2.5-2.5"/>
  </svg>`,
  inputs: {
    projection: input(choice(...lenses), lenses[0]),
    angle: input(number(), optics.angle),
    height: input(number(), optics.height),
    frame: input(vector(2), optics.frame),
    clip: input(vector(2), optics.clip),
  },
  when: { angle: { projection: "Perspective" }, height: { projection: "Orthographic" } },
  outputs: { lens: lensShape },
  labels: { inputs: { angle: "View angle", height: "Ortho height", clip: "Clipping" } },
  execute({ inputs, config }) {
    const { projection, frame, clip } = inputs, flat = projection === "Orthographic";
    const angle = flat ? config.angle : inputs.angle, height = flat ? inputs.height : config.height;
    if ([projection, angle, height, frame, clip].includes(null)) return null;
    return { lens: {
      projection, angle: clamp(angle, 1, 179), height: Math.max(0.001, height),
      frame: frame.map(n => Math.max(0.001, n)), clip: ordered(clip),
    } };
  },
  actions: {
    focus({ start, data: { key }, dx, shift }) {
      if (!dx) return {};
      const travel = dx * ringWidth / (75 * 0.55) / (shift ? 10 : 1);
      if (key === "angle") return { angle: clamp(Math.round((start.angle - travel * 10) * 10) / 10, 1, 179) };
      return { height: Math.max(0.001, Number((start.height - travel * nice(start.height / 5)).toPrecision(5))) };
    },
  },
  display(context) {
    const [near, far] = ordered(instruments.sample(context, "clip") ?? optics.clip);
    const read = key => instruments.sample(context, key);
    const settings = { projection: read("projection"), angle: read("angle"), height: read("height") };
    return [
      instruments.bank("projection", lenses),
      ui.ports(barrel(context, settings), { output: "lens" }),
      pair(context, "frame", ["Width", "Height"], [{ min: 0.001 }, { min: 0.001 }]),
      pair(context, "clip", ["Near", "Far"], [{ min: least, max: Math.max(least, far * (1 - 1e-9)) }, { min: near * (1 + 1e-9) }]),
    ];
  },
};
