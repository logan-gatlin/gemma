import { all, type Degrees, type Numbers, type Range, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, column, field as control, plate, readout, row } from "@gemma/ui";
import { mapColumn, plugged, raw } from "@gemma/core/internal.ts";
import type { Column } from "@gemma/graphics/pass.ts";
import { takes, weigh } from "./weights.ts";
import { positionOf, type Location } from "./elements.ts";
import { directionOf, radar, type Zone } from "./radar.ts";

const spotOf = (element: Location) => "position" in element ? element.position : element;

function fieldOf(values: Row, { shape, mode }: Falloff): Zone | null {
  const { position, reach, fadeWidth, rotation, tilt } = values, center = positionOf(position);
  if (!center || reach === null || fadeWidth === null) return null;
  const zone = { center, reach, soft: fadeWidth, normal: null, edge: mode === "Edge" };
  if (shape === "Circle") return zone;
  return rotation == null || tilt == null ? null : { ...zone, normal: directionOf(rotation, tilt) };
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
    const wired = plugged(key), stroke = wired ? "cable" : "bright";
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

type Row = {
  /** The place to weigh, or a list of places. */
  place: Location | null;
  /** Where the effect starts from. */
  position: Vector2 | Vector3 | null;
  /** How far from its position the effect stays full. */
  reach: number | null;
  /** How far it takes to fade from full to nothing. */
  fadeWidth: Range<0> | null;
  /** The direction of the line, in degrees. */
  rotation: Degrees | null;
  /** How far the line leans into the depth, in degrees. */
  tilt: Degrees | null;
};

type Result = {
  /** How strong the effect is at each place, from 0 to 1. */
  weight: number | null;
};

export default class Falloff {
  static meta = {
    name: "Falloff", accent: "#ffb45c",
    description: "Weigh a place from 0 to 1 by its distance from a line, plane, circle or sphere",
    tags: ["influence", "point weight", "soft selection", "field", "effector", "wave", "ripple", "radial", "distance", "soft", "gradient", "mask", "per element", "animation", "near", "nearby", "strength", "fade"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="9" cy="9" r="2.6" fill="currentColor" stroke="none"/><path d="M9 4.1a4.9 4.9 0 0 1 0 9.8a4.9 4.9 0 0 1 0-9.8" stroke-opacity=".75"/>
      <circle cx="9" cy="9" r="7.5" stroke-opacity=".4"/>
    </svg>`,
  };
  shape: "Line" | "Circle" = "Line";
  mode: "Fill" | "Edge" = "Fill";
  position: Vector2 | Vector3 = [0, 0, 0];
  reach = 200;
  fadeWidth: Range<0> = 200;
  rotation: Degrees = 0;
  tilt: Degrees = 0;

  execute(given: readonly Row[]): readonly Result[] {
    const mapped = mapColumn<Falloff>(given, "place", shared => {
      const spots = raw<Column>("place") ?? raw<Column>("place", "position");
      if (!spots || !takes(spots)) return null;
      const field = fieldOf(shared, this);
      const weight = field && weigh(field, spots);
      return weight && { weight };
    });
    if (mapped) return mapped;
    let before: Row | undefined, field: Zone | null = null;
    return given.map(row => {
      if (!before || before.position !== row.position || before.reach !== row.reach ||
          before.fadeWidth !== row.fadeWidth || before.rotation !== row.rotation || before.tilt !== row.tilt) {
        field = fieldOf(row, this);
        before = row;
      }
      return { weight: field && row.place && weightAt(field, spotOf(row.place)) };
    });
  }

  display(given: Row) {
    const { shape, mode } = this, { place, reach, fadeWidth, rotation, tilt } = given;
    const zone = fieldOf(given, this), edge = mode === "Edge", spot = place && spotOf(place);
    const { inputs, outputs, index } = all<Falloff>();
    const places = inputs.map(row => positionOf(row.place)), weights = outputs.map(row => row.weight);
    const scope = radar({
      field: zone, position: given.position, places, weights, chosen: index,
      weightAt: at => zone ? weightAt(zone, at) : 0, rotation: rotation ?? 0, tilt: tilt ?? 0,
      angle: shape === "Line" && !plugged("rotation") && !plugged("tilt"),
    });
    const card = plate(
      row(column(
        readout(spot?.length === 3 && spot[2] === 0 ? spot.slice(0, 2) : spot, { size: 13 }).width(rail).height(40).ports({ input: "place" }),
        dial("reach", reach, edge), dial("fadeWidth", fadeWidth, edge), dial("rotation", shape === "Line" ? rotation : undefined, edge), dial("tilt", shape === "Line" ? tilt : undefined, edge),
      ), scope),
      control("position", { step: 1 }), control("shape"), control("mode"),
    );
    return shape === "Line" ? card : card.hide("rotation").hide("tilt");
  }
}
