import { choice, input, instruments, number, ui, union, vector } from "@gemma/core";
import { place, positionOf } from "./elements.js";
import { directionOf, pullCenter, pullFront, pullSoft, radar } from "./radar.js";

const shapes = ["Line", "Circle"], modes = ["Fill", "Edge"];
const settings = ["shape", "mode", "center", "reach", "soft"];

const places = new WeakMap();
function placesOf(elements) {
  if (!places.has(elements)) places.set(elements, elements.map(element => element && positionOf(element)));
  return places.get(elements);
}

function fieldOf(values) {
  const { shape, mode, center, reach, soft, angle, tilt } = values, line = shape === "Line";
  if (shape === null || mode === null || center === null || reach === null || soft === null || line && (angle === null || tilt === null)) return null;
  return {
    center: positionOf(center), reach, soft: Math.max(0, soft),
    normal: line ? directionOf(angle, tilt) : null, edge: mode === "Edge",
  };
}

function weightAt({ center, reach, soft, normal, edge }, at) {
  const x = at[0] - center[0], y = at[1] - center[1], z = at[2] - center[2];
  const gap = (normal ? x * normal[0] + y * normal[1] + z * normal[2] : Math.sqrt(x * x + y * y + z * z)) - reach;
  const away = edge ? Math.abs(gap) : Math.max(0, gap);
  return away === 0 ? 1 : Math.max(0, 1 - away / soft) || 0;
}

const span = (from, to) => `M${from} 34H${to}M${from + 2.5} 31.5L${from} 34L${from + 2.5} 36.5M${to - 2.5} 31.5L${to} 34L${to - 2.5} 36.5`;
const signs = {
  reach({ draw, path }, color, edge) {
    path(edge ? "M7 27L18 12L29 27" : "M18 12L29 27", color + "70", 1.4);
    if (!edge) draw.path("M6 12H18V27H6Z", { fill: color + "80" });
    path(edge ? "M18 11V27" : "M6 12H18V27", color, 1.8);
    path(span(6, 18), color, 1.3);
  },
  soft({ draw, path }, color, edge) {
    draw.path(edge ? "M18 12L29 27H7Z" : "M18 12L29 27H18Z", { fill: color + "80" });
    path(edge ? "M18 12V27" : "M6 12H18V27", color + "70", 1.4);
    path(edge ? "M7 27L18 12L29 27" : "M18 12L29 27", color, 1.8);
    path(span(18, 29), color, 1.3);
  },
  angle({ path }, color) {
    path("M9 29H26M9 29L22 15", color, 1.6);
    path("M19 29A10 10 0 0 0 15.8 21.7", color, 1.2);
  },
  tilt({ path }, color) {
    path("M8 27L20 30L27 24L15 21Z", color + "90", 1.2);
    path("M17.5 25.5V13M14.5 16L17.5 13L20.5 16", color, 1.6);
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
    shape: input(choice(...shapes), "Line"), mode: input(choice(...modes), "Fill"),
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
      fault: element !== null && !places[context.item] ? "No position" : undefined,
      weightAt: at => weightAt(field, at),
      free: { soft: free("soft"), center: free("center"), reach: free("reach"), angle: line && free("angle") && free("tilt") },
    });
    const rail = 91, h = radar.height / 5;
    const info = instruments.face(rail, h, p => {
      p.well(0, 0, rail, h);
      const at = [element?.position ?? element].flat(), shown = at[2] === 0 ? at.slice(0, 2) : at, wide = (rail - 10) / shown.length;
      shown.forEach((n, i) => p.number(n, { x: 5 + i * wide, y: h / 2, width: wide - 3, size: shown.length > 2 ? 11 : 13, slots: 1, compact: true,
        digits: shown.length > 2 ? 3 : 4, color: instruments.mint }));
    });
    const range = (key, unit = "") => {
      const control = instruments.numberFace(context, key, {
        width: rail, height: h, inlineEntry: true, ...(key === "soft" && { min: 0 }), step: unit ? 1 : 0.01,
      }, (p, r) => {
        p.well(0, 0, rail, h);
        if (!r.entry) signs[key](p, r.color, values.mode === "Edge");
        p.number(r.value, { x: r.entry ? 9 : 32, y: h / 2, width: rail - (r.entry ? 18 : 41), size: 14, slots: 1, compact: true, color: r.color, unit, entry: r.entry });
      });
      return ui.ports(control, { input: key });
    };
    const sidebar = ui.column([
      ui.ports(ui.fixed(rail, h, info), { input: "element" }),
      range("reach"), range("soft"), range("angle", "°"), range("tilt", "°"),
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
