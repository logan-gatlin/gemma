import { input, node, output, ui, union, type Mesh, optional } from "@gemma/core";
import { plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { isMesh } from "./copies.ts";
import { namedDots } from "./dots.ts";
import { isTable, placesOf, spotsShape, withoutGaps, type Places } from "./places.ts";
import { geometry, linesShape, material, object, objects, placement, type Lines } from "./shapes.ts";

const kept = (given: Mesh | Lines | Places) => isMesh(given) || "links" in given ? given : namedDots(isTable(given) ? given : placesOf(given));

export default node({
  name: "Object",
  description: "Keep a mesh, dots or lines, their transform and their material together in a scene",
  tags: ["scene", "geometry", "transform", "render", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: {
    geometry: input(union(geometry, linesShape, spotsShape), null, "The mesh, dots or lines to show."),
    transform: input(optional(placement), null, "Where it stands, how it is turned and how large it is."),
    material: input(optional(material()), null, "How its surface looks."),
  },
  outputs: { object: output(object(), "The object, for Render.") },
  execute({ geometry: given, transform, material }) {
    if (!given || transform === null || material === null) return null;
    return { object: objects.from({ geometry: kept(given), ...(transform && { placement: transform }), ...(material && { material }) }) };
  },
  display({ ports }) {
    const given = ports.geometry.value, transform = ports.transform.value, material = ports.material.value;
    return [
      ui.ports(ui.readout(given && ("links" in given ? "Lines" : isMesh(given) ? plural(about(given).vertices / 3, "triangle") : plural(withoutGaps(given).length, "dot"))), { input: "geometry" }),
      ui.ports(ui.readout(transform && transform.origin.map(n => +n.toFixed(2)).join("   ")), { input: "transform", output: "object" }),
      ui.ports(ui.readout(material && (material.image ? "Textured" : "Tinted")), { input: "material" }),
    ];
  },
});
