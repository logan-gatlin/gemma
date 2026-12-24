import { choice, input, instruments, number, ui, union, vector } from "@gemma/core";
import { place, positionOf } from "./elements.js";
import { directionOf, pullCenter, pullFront, pullSoft, radar } from "./radar.js";

const shapes = ["Line", "Circle"], modes = ["Fill", "Edge"], ramps = ["Smooth", "Linear"];
const settings = ["shape", "mode", "ramp", "center", "reach", "soft"];

const places = new WeakMap();
function placesOf(elements) {
  if (!places.has(elements)) places.set(elements, elements.map(element => element && positionOf(element)));
  return places.get(elements);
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

const signs = {
  reach({ draw, line }, color) {
    draw.rect(9, 11, 15, 14, { fill: color + "80" });
    line(24.5, 9, 24.5, 27, color, 1.8);
  },
  soft({ draw, line }, color) {
    line(9.5, 9, 9.5, 27, color, 1.8);
    for (let i = 0; i < 8; i++) draw.rect(11 + 2 * i, 11, 2, 14, { fill: color + Math.round(150 * (1 - i / 7)).toString(16).padStart(2, "0") });
  },
  angle({ path }, color) {
    path("M9 25H26M9 25L22 11", color, 1.6);
    path("M19 25A10 10 0 0 0 15.8 17.7", color, 1.2);
  },
  tilt({ path }, color) {
    path("M8 23L20 26L27 20L15 17Z", color + "90", 1.2);
    path("M17.5 21.5V9M14.5 12L17.5 9L20.5 12", color, 1.6);
  },
};

export default {
  name: "Falloff", accent: "#ffb45c", housing: "meter",
  description: "Weigh a place from 0 to 1 by its distance from a line, plane, circle or sphere",
  tags: ["field", "influence", "effector", "wave", "ripple", "line", "plane", "circle", "sphere", "radial", "distance",
    "soft", "gradient", "mask", "per element", "animation"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="2.6" fill="currentColor" stroke="none"/><path d="M9 4.1a4.9 4.9 0 0 1 0 9.8a4.9 4.9 0 0 1 0-9.8" stroke-opacity=".75"/>
    <circle cx="9" cy="9" r="7.5" stroke-opacity=".4"/>
  </svg>`,
  inputs: {
    element: place,
    center: input(union(vector(2), vector(3)), [0, 0, 0]),
    reach: input(number(), 2), soft: input(number(), 2),
    angle: input(number(), 0), tilt: input(number(), 0),
    shape: input(choice(...shapes), "Line"), mode: input(choice(...modes), "Fill"), ramp: input(choice(...ramps), "Smooth"),
  },
  when: { angle: { shape: "Line" }, tilt: { shape: "Line" } },
  outputs: { weight: number() },
  labels: { inputs: { element: "Place", soft: "Softness", tilt: "Tilt to Z" } },
  execute({ inputs }) {
    const field = fieldOf(inputs), { element } = inputs;
    return { weight: field && element && weightAt(field, positionOf(element)) };
  },
  all: ["element", "weight"],
  actions: { center: pullCenter, front: pullFront, soften: pullSoft },
  display(context) {
    const values = Object.fromEntries([...settings, "angle", "tilt"].map(key => [key, instruments.sample(context, key)]));
    const element = context.ports.element.value, elements = context.ports.element.all, places = placesOf(elements);
    const free = key => !context.ports[key].connected, line = values.shape === "Line";
    const field = fieldOf(values);
    const scope = radar({
      field, places, weights: context.output.all("weight"), chosen: context.item,
      fault: element !== null && !places[context.item] ? "Position missing" : undefined,
      weightAt: at => weightAt(field, at),
      free: { soft: free("soft"), center: free("center"), reach: free("reach"), angle: line && free("angle") && free("tilt") },
    });
    const rail = 91, h = 36;
    const info = instruments.face(rail, h, p => {
      p.well(0, 0, rail, h);
      const at = [element?.position ?? element].flat(), shown = at[2] === 0 ? at.slice(0, 2) : at, wide = (rail - 10) / shown.length;
      shown.forEach((n, i) => p.number(n, { x: 5 + i * wide, y: 18, width: wide - 3, size: shown.length > 2 ? 11 : 13, slots: 1, compact: true,
        digits: shown.length > 2 ? 3 : 4, color: instruments.mint }));
    });
    const range = (key, unit = "") => {
      const control = instruments.numberFace(context, key, {
        width: rail, height: h, inlineEntry: true, ...(key === "soft" && { min: 0 }), step: unit ? 1 : 0.01,
      }, (p, r) => {
        p.well(0, 0, rail, h);
        if (!r.entry) signs[key](p, r.color);
        p.number(r.value, { x: r.entry ? 9 : 30, y: 18, width: rail - (r.entry ? 18 : 39), size: 14, slots: 1, compact: true, color: r.color, unit, entry: r.entry });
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
      ui.ports(ui.fixed(rail, h, info), { input: "element" }),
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
