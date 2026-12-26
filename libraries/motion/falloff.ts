import { choice, input, instruments, memo, node, number, output, ui, union, vector, type Field, type Numbers, type Tools, type ValueOf, type Vector2, type Vector3 } from "@gemma/core";
import { place, positionOf } from "./elements.ts";
import { directionOf, pullCenter, pullFront, pullSoft, radar, type Center, type Front, type Soft, type Zone } from "./radar.ts";

const shapes = ["Line", "Circle"] as const, modes = ["Fill", "Edge"] as const;
const settings = ["position", "reach", "fadeWidth", "rotation", "tilt"] as const;
interface Values {
  readonly position: Vector2 | Vector3 | null;
  readonly reach: number | null;
  readonly fadeWidth: number | null;
  readonly rotation: number | null;
  readonly tilt: number | null;
}
interface Form { readonly shape: typeof shapes[number]; readonly mode: typeof modes[number] }

const placesOf = memo((elements: readonly unknown[]) => elements.map(positionOf));
const spotOf = (element: ValueOf<typeof place>) => "position" in element ? element.position : element;

function fieldOf(values: Values, { shape, mode }: Form): Zone | null {
  const { position, reach, fadeWidth, rotation, tilt } = values, center = positionOf(position);
  if (!center || reach === null || fadeWidth === null) return null;
  const zone = { center, reach, soft: Math.max(0, fadeWidth), normal: null, edge: mode === "Edge" };
  if (shape === "Circle") return zone;
  return rotation === null || tilt === null ? null : { ...zone, normal: directionOf(rotation, tilt) };
}

let given: Partial<Values & Form> = {}, field: Zone | null = null;
function sameField(values: Values, config: Form) {
  const { shape, mode } = config, { position, reach, fadeWidth, rotation, tilt } = values;
  if (given.position !== position || given.reach !== reach || given.fadeWidth !== fadeWidth || given.rotation !== rotation || given.tilt !== tilt || given.shape !== shape || given.mode !== mode) {
    given = { shape, mode, position, reach, fadeWidth, rotation, tilt };
    field = fieldOf(values, config);
  }
  return field;
}

function weightAt({ center, reach, soft, normal, edge }: Zone, at: Numbers) {
  const x = at[0] - center[0], y = at[1] - center[1], z = (at[2] ?? 0) - center[2];
  const gap = (normal ? x * normal[0] + y * normal[1] + z * normal[2] : Math.sqrt(x * x + y * y + z * z)) - reach;
  const away = edge ? Math.abs(gap) : Math.max(0, gap);
  return away === 0 ? 1 : Math.max(0, 1 - away / soft) || 0;
}

const span = (from: number, to: number) => `M${from} 34H${to}M${from + 2.5} 31.5L${from} 34L${from + 2.5} 36.5M${to - 2.5} 31.5L${to} 34L${to - 2.5} 36.5`;
const signs = {
  reach({ draw, path }: Tools, color: string, edge: boolean) {
    path(edge ? "M7 27L18 12L29 27" : "M18 12L29 27", color + "70", 1.4);
    if (!edge) draw.path("M6 12H18V27H6Z", { fill: color + "80" });
    path(edge ? "M18 11V27" : "M6 12H18V27", color, 1.8);
    path(span(6, 18), color, 1.3);
  },
  fadeWidth({ draw, path }: Tools, color: string, edge: boolean) {
    draw.path(edge ? "M18 12L29 27H7Z" : "M18 12L29 27H18Z", { fill: color + "80" });
    path(edge ? "M18 12V27" : "M6 12H18V27", color + "70", 1.4);
    path(edge ? "M7 27L18 12L29 27" : "M18 12L29 27", color, 1.8);
    path(span(18, 29), color, 1.3);
  },
  rotation({ path }: Tools, color: string) {
    path("M9 29H26M9 29L22 15", color, 1.6);
    path("M19 29A10 10 0 0 0 15.8 21.7", color, 1.2);
  },
  tilt({ path }: Tools, color: string) {
    path("M8 27L20 30L27 24L15 21Z", color + "90", 1.2);
    path("M17.5 25.5V13M14.5 16L17.5 13L20.5 16", color, 1.6);
  },
};

export default node({
  name: "Falloff", accent: "#ffb45c",
  description: "Weigh a place from 0 to 1 by its distance from a line, plane, circle or sphere",
  tags: ["influence", "field", "effector", "wave", "ripple", "radial", "distance", "soft", "gradient", "mask", "per element", "animation", "near", "nearby", "strength", "fade"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="2.6" fill="currentColor" stroke="none"/><path d="M9 4.1a4.9 4.9 0 0 1 0 9.8a4.9 4.9 0 0 1 0-9.8" stroke-opacity=".75"/>
    <circle cx="9" cy="9" r="7.5" stroke-opacity=".4"/>
  </svg>`,
  types: {} as { data: { move: Center; front: Front; soften: Soft } },
  inputs: {
    place: input(place, null, "The place to weigh, or a list of places."),
    position: input(union(vector(2), vector(3)), [0, 0, 0], "Where the effect starts from."),
    reach: input(number(), 200, "How far from its position the effect stays full."),
    fadeWidth: input(number(), 200, "How far it takes to fade from full to nothing."),
    rotation: input(number(), 0, "The direction of the line, in degrees."),
    tilt: input(number(), 0, "How far the line leans into the depth, in degrees."),
  },
  config: { shape: "Line", mode: "Fill" },
  validate: { shape: choice(...shapes), mode: choice(...modes) },
  when: { rotation: ({ config }) => config.shape === "Line", tilt: ({ config }) => config.shape === "Line" },
  outputs: { weight: output(number(), "How strong the effect is at each place, from 0 to 1.") },
  execute({ inputs, config }) {
    const field = sameField(inputs, config), { place } = inputs;
    return { weight: field && place && weightAt(field, spotOf(place)) };
  },
  actions: { move: pullCenter, front: pullFront, soften: pullSoft },
  display(context) {
    const values = instruments.samples(context, settings), { shape, mode } = context.config;
    const place = context.ports.place.value, spot = place && spotOf(place), places = placesOf(context.ports.place.all);
    const free = (key: keyof Values) => !context.ports[key].connected, line = shape === "Line";
    const field = fieldOf(values, context.config);
    const scope = radar({
      field, places, weights: context.allOutputs.weight, chosen: context.item, keep: context.keep,
      weightAt: at => field ? weightAt(field, at) : 0,
      free: { soft: free("fadeWidth"), center: free("position"), reach: free("reach"), angle: line && free("rotation") && free("tilt") },
    });
    const rail = 91, h = radar.height / 5;
    const setting = (key: keyof typeof signs, rules?: Field) => ui.number(key, { step: 1, ...rules, width: rail, height: h, inset: 32,
      sign: (p, { color }) => signs[key](p, color, mode === "Edge") });
    const sidebar = ui.column([
      ui.ports(ui.readout(spot?.length === 3 && spot[2] === 0 ? spot.slice(0, 2) : spot, { width: rail, height: h }), { input: "place" }),
      setting("reach"), setting("fadeWidth", { min: 0 }), setting("rotation", { unit: "°", step: 1 }), setting("tilt", { unit: "°", step: 1 }),
    ], { gap: "joined" });
    return [
      ui.column([
        ui.row([sidebar, ui.ports(scope, { output: "weight", at: radar.weight })], { gap: "tight" }),
        ui.vector("position", ["X", "Y", "Z"], { step: 1 }),
      ], { gap: "tight" }),
      ui.select("shape", { options: shapes }),
      ui.select("mode", { options: modes }),
    ];
  },
});
