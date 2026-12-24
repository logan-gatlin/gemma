import { choice, input, instruments, number, ui, union, vector } from "@gemma/core";
import { lengthOf, perElement, placed, positionsOf } from "./elements.js";
import { directionOf, pullCenter, pullFront, pullSoft, radar } from "./radar.js";

const shapes = ["Line", "Circle"], modes = ["Fill", "Edge"], ramps = ["Smooth", "Linear"];
const settings = ["shape", "mode", "ramp", "center", "reach", "soft"];

const positions = new WeakMap();
function cachedPositions(elements) {
  if (!positions.has(elements)) positions.set(elements, positionsOf(elements));
  return positions.get(elements);
}

function fieldOf(values) {
  const { shape, mode, ramp, center, reach, soft, angle, tilt } = values, line = shape === "Line";
  if (settings.some(key => values[key] === null) || (line && (angle === null || tilt === null))) return null;
  return {
    center: [center[0], center[1], center[2] ?? 0], reach, soft: Math.max(0, soft),
    normal: line ? directionOf(angle, tilt) : null, edge: mode === "Edge", smooth: ramp === "Smooth",
  };
}

function weightAt({ center, reach, soft, normal, edge, smooth }, at) {
  const x = at[0] - center[0], y = at[1] - center[1], z = at[2] - center[2];
  const gap = (normal ? x * normal[0] + y * normal[1] + z * normal[2] : Math.sqrt(x * x + y * y + z * z)) - reach;
  const away = edge ? Math.abs(gap) : Math.max(0, gap);
  const near = away === 0 ? 1 : Math.max(0, 1 - away / soft) || 0;
  return smooth ? near * near * (3 - 2 * near) : near;
}

export default {
  name: "Falloff", accent: "#ffb45c", housing: "meter",
  description: "Weight each element from 0 to 1 by its distance from a line, plane, circle or sphere",
  tags: ["field", "influence", "effector", "wave", "ripple", "line", "plane", "circle", "sphere", "radial", "distance",
    "soft", "gradient", "mask", "per element", "animation"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="2.6" fill="currentColor" stroke="none"/><path d="M9 4.1a4.9 4.9 0 0 1 0 9.8a4.9 4.9 0 0 1 0-9.8" stroke-opacity=".75"/>
    <circle cx="9" cy="9" r="7.5" stroke-opacity=".4"/>
  </svg>`,
  inputs: {
    elements: placed,
    center: input(union(vector(2), vector(3)), [0, 0, 0]),
    reach: input(number(), 2), soft: input(number(), 2),
    angle: input(number(), 0), tilt: input(number(), 0),
    shape: input(choice(...shapes), "Line"), mode: input(choice(...modes), "Fill"), ramp: input(choice(...ramps), "Smooth"),
  },
  outputs: ({ shapes }) => ({ weight: perElement(lengthOf(shapes.elements)) }),
  labels: { inputs: { soft: "Softness", tilt: "Tilt to Z" }, outputs: { weight: "Weights" } },
  execute({ inputs }) {
    const field = fieldOf(inputs), places = inputs.elements && cachedPositions(inputs.elements);
    return { weight: field && places ? places.map(at => weightAt(field, at)) : null };
  },
  actions: { center: pullCenter, front: pullFront, soften: pullSoft },
  display(context) {
    const values = Object.fromEntries([...settings, "angle", "tilt"].map(key => [key, instruments.sample(context, key)]));
    const elements = context.ports.elements.value, places = elements && cachedPositions(elements);
    const free = key => !context.ports[key].connected, line = values.shape === "Line";
    const field = fieldOf(values);
    const scope = radar({
      field, places, weights: context.output("weight"),
      fault: elements && !places ? "Position missing" : undefined,
      weightAt: at => weightAt(field, at),
      free: { soft: free("soft"), center: free("center"), reach: free("reach"), angle: line && free("angle") && free("tilt") },
    });
    const rail = 91, h = 36;
    const info = instruments.face(rail, h, p => {
      p.well(0, 0, rail, h);
      const count = elements?.length;
      p.text(rail / 2, 22, !elements ? "Empty" : count === 1 ? "1 element" : count + " elements", elements ? instruments.mint : instruments.dim, 13, "middle", rail - 12);
    });
    const range = (key, unit = "") => {
      const control = instruments.numberFace(context, key, {
        width: rail, height: h, inlineEntry: true, ...(key === "soft" && { min: 0 }), step: unit ? 1 : 0.01,
      }, (p, r) => {
        const color = unit && !line ? instruments.low : r.color;
        p.well(0, 0, rail, h);
        p.number(r.value, { x: 9, y: 18, width: rail - 18, size: 14, slots: 1, compact: true, color, unit, entry: r.entry });
      });
      return ui.ports(control, { input: key });
    };
    const ramp = instruments.face(rail, h, p => {
      p.well(0, 0, rail, h);
      const smooth = values.ramp === "Smooth";
      p.path(smooth ? "M9 25C22 25 16 11 29 11" : "M9 25L29 11", free("ramp") ? instruments.amber : instruments.mint, 1.6);
      p.text(rail - 9, 22, values.ramp ?? "—", instruments.ivory, 12, "end");
    });
    if (free("ramp")) ramp.cursor("pointer").onPress(ui.set("ramp", values.ramp === "Smooth" ? "Linear" : "Smooth"));
    const sidebar = ui.column([
      ui.ports(ui.fixed(rail, h, info), { input: "elements" }),
      range("reach"), range("soft"), range("angle", "°"), range("tilt", "°"),
      ui.ports(ui.fixed(rail, h, ramp), { input: "ramp" }),
    ], { gap: "joined" });
    const center = [0, 1, 2].map(i => instruments.numberFace(context, "center", {
      width: 107, height: 32, inlineEntry: true, path: [i], step: 0.01,
    }, (p, r) => {
      p.well(0, 0, 107, 32);
      p.text(8, 20, "XYZ"[i], instruments.low, 12, "start");
      p.number(values.center ? values.center[i] ?? 0 : null, { x: 22, width: 77, size: 14, slots: 1, compact: true,
        color: r.connected ? instruments.mint : r.color, entry: r.entry });
    }));
    return [
      ui.column([
        ui.row([sidebar, ui.ports(scope, { output: "weight", at: radar.weight })], { gap: "tight" }),
        ui.ports(ui.row(center, { gap: "tight" }), { input: "center" }),
      ], { gap: "tight" }),
      instruments.bank("shape", shapes),
      instruments.bank("mode", modes),
    ];
  },
};
