import { all, choice, input, number, output, setting, union, vector, type Numbers, type ValueOf, type Vector2, type Vector3, typeOf } from "@gemma/core";
import { memo, node, raw } from "@gemma/core/internal.ts";
import type { Column } from "@gemma/graphics/pass.ts";
import { canvas, column, field as control, plate, readout, row } from "@gemma/ui";
import { place, positionOf } from "./elements.ts";
import { directionOf, radar, type Zone } from "./radar.ts";
import { takes, weigh } from "./weights.ts";

const shapes = ["Line", "Circle"] as const, modes = ["Fill", "Edge"] as const;
interface Values {
  readonly position: Vector2 | Vector3 | null;
  readonly reach: number | null;
  readonly fadeWidth: number | null;
  readonly rotation?: number | null;
  readonly tilt?: number | null;
}
interface Form { readonly shape: typeof shapes[number]; readonly mode: typeof modes[number] }

const placesOf = memo((elements: readonly unknown[]) => elements.map(positionOf));
const spotOf = (element: ValueOf<typeof place>) => "position" in element ? element.position : element;

function fieldOf(values: Values, { shape, mode }: Form): Zone | null {
  const { position, reach, fadeWidth, rotation, tilt } = values, center = positionOf(position);
  if (!center || reach === null || fadeWidth === null) return null;
  const zone = { center, reach, soft: fadeWidth, normal: null, edge: mode === "Edge" };
  if (shape === "Circle") return zone;
  return rotation == null || tilt == null ? null : { ...zone, normal: directionOf(rotation, tilt) };
}

const isMany = ({ position, reach, fadeWidth, rotation, tilt }: Values) => [reach, fadeWidth, rotation, tilt, ...position ?? []].some(value => value !== null && typeof value === "object");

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
const rail = 125;
function dial(key: "reach" | "fadeWidth" | "rotation" | "tilt", value: number | null | undefined, edge: boolean) {
  if (value === undefined) return null;
  return canvas(rail, 40, p => {
    const wired = !!typeOf(key), stroke = wired ? "cable" : "bright";
    p.rect(0, 0, rail, 40, wired ? "glass" : "paper");
    if (key === "rotation") p.path("M9 29H26M9 29L22 15M19 29A10 10 0 0 0 15.8 21.7", { stroke, width: 1.6 });
    else if (key === "tilt") p.path("M8 27L20 30L27 24L15 21ZM17.5 25.5V13M14.5 16L17.5 13L20.5 16", { stroke, width: 1.4 });
    else {
      const reach = key === "reach";
      p.path(edge ? "M7 27L18 12L29 27" : "M6 12H18L29 27", { stroke, width: 1.4 });
      p.path("M18 12V27", { stroke, width: 1.4 });
      if (!reach || !edge) p.path(reach ? "M6 12H18V27H6Z" : edge ? "M18 12L29 27H7Z" : "M18 12L29 27H18Z", { fill: stroke, opacity: 0.42 });
      p.path(reach ? span(6, 18) : span(18, 29), { stroke, width: 1.3 });
    }
    p.show(value, 32, 0, rail - 32, 40, { type: key, fill: "#00000000", step: 1 });
  }).ports({ input: key });
}

export default node({
  name: "Falloff", accent: "#ffb45c",
  description: "Weigh a place from 0 to 1 by its distance from a line, plane, circle or sphere",
  tags: ["influence", "field", "effector", "wave", "ripple", "radial", "distance", "soft", "gradient", "mask", "per element", "animation", "near", "nearby", "strength", "fade"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="2.6" fill="currentColor" stroke="none"/><path d="M9 4.1a4.9 4.9 0 0 1 0 9.8a4.9 4.9 0 0 1 0-9.8" stroke-opacity=".75"/>
    <circle cx="9" cy="9" r="7.5" stroke-opacity=".4"/>
  </svg>`,
  settings: { shape: setting(choice(...shapes), "Line"), mode: setting(choice(...modes), "Fill") },
  inputs: ({ shape }) => ({
    place: input(place, null, "The place to weigh, or a list of places."),
    position: input(union(vector(2), vector(3)), [0, 0, 0], "Where the effect starts from."),
    reach: input(number(), 200, "How far from its position the effect stays full."),
    fadeWidth: input(number({ min: 0 }), 200, "How far it takes to fade from full to nothing."),
    ...shape === "Line" && {
      rotation: input(number({ unit: "°" }), 0, "The direction of the line, in degrees."),
      tilt: input(number({ unit: "°" }), 0, "How far the line leans into the depth, in degrees."),
    },
  }),
  outputs: { weight: output(number(), "How strong the effect is at each place, from 0 to 1.") },
  execute(given) {
    const field = sameField(given, given), { place } = given;
    return { weight: field && place && weightAt(field, spotOf(place)) };
  },
  whole(given) {
    const places = raw<Column>("place") ?? raw<Column>("place", "position");
    if (!places || !takes(places) || isMany(given)) return null;
    const field = sameField(given, given), weight = field && weigh(field, places);
    return field && !weight ? null : { weight };
  },
  display(given, { weight = null }) {
    const { place, shape, mode, reach, fadeWidth, rotation, tilt } = given, zone = fieldOf(given, given), edge = mode === "Edge";
    const [inputs, results] = all(), spot = place && spotOf(place);
    const weights = results.weight, places = !Array.isArray(weights) ? [positionOf(spot)] : weights.length ? placesOf(inputs.place) : [];
    const scope = radar({
      field: zone, position: given.position, places, weights: Array.isArray(weights) ? weights : [weight], chosen: results.item,
      weightAt: at => zone ? weightAt(zone, at) : 0, rotation: rotation ?? 0, tilt: tilt ?? 0,
      angle: shape === "Line" && !typeOf("rotation") && !typeOf("tilt"),
    });
    return plate(
      row(column(
        readout(spot?.length === 3 && spot[2] === 0 ? spot.slice(0, 2) : spot, { size: 13 }).width(rail).height(40).ports({ input: "place" }),
        dial("reach", reach, edge), dial("fadeWidth", fadeWidth, edge), dial("rotation", shape === "Line" ? rotation : undefined, edge), dial("tilt", shape === "Line" ? tilt : undefined, edge),
      ), scope),
      control("position", { step: 1 }), control("shape"), control("mode"),
    );
  },
});
