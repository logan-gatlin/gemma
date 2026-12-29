import { input, node, output, union, type ValueOf, optional } from "@gemma/core";
import { canvas, plate, readout, words } from "@gemma/ui";
import { plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { isMesh } from "./copies.ts";
import { hasSplats, namedDots } from "./dots.ts";
import { visibleLinks } from "./lines.ts";
import { isTable, placesOf, spotsShape, withoutGaps, type Places } from "./places.ts";
import { geometry, linesShape, material, object, objects, placement, type Lines } from "./shapes.ts";

const kept = (given: ValueOf<typeof geometry> | Lines | Places) => isMesh(given) || "links" in given ? given : namedDots(isTable(given) ? given : placesOf(given));

export default node({
  name: "Object",
  description: "Keep a mesh, dots, splats or lines together with their transform and material",
  tags: ["scene", "geometry", "transform", "render", "3d", "material"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M9 1 16 5V13L9 17 2 13V5ZM2 5 9 9 16 5M9 9V17"/>
  </svg>`,
  inputs: {
    geometry: input(union(geometry, linesShape, spotsShape), null, "The mesh, dots, splats or lines to show."),
    transform: input(optional(placement), null, "Where it stands, how it is turned and how large it is."),
    material: input(optional(material()), null, "How surfaces look (splats use tint and opacity, ignoring lights, textures and shaders)."),
  },
  outputs: { object: output(object(), "The object, for Render.") },
  execute({ geometry: given, transform, material }) {
    if (!given || transform === null || material === null) return null;
    return {
      object: objects.from({ geometry: kept(given), ...(transform && { placement: transform }), ...(material && { material }) }),
      lines: "links" in given ? () => {
        const count = visibleLinks(given);
        return count === null ? null : plural(count, "line");
      } : null,
    };
  },
  display({ geometry: given, transform, material }, { lines }) {
    const mesh = given && isMesh(given) ? given : null;
    const shape = given && ("links" in given ? lines : isMesh(given) ? plural(about(given).vertices / 3, "triangle") : plural(withoutGaps(given).length, hasSplats(given) ? "splat" : "dot"));
    return plate(
      canvas(232, 134, p => {
        p.rect(0, 0, 232, 134, "glass");
        if (!mesh) return p.show(shape, 8, 0, 216, 134, { color: "cable" });
        p.show(mesh, 5, 5, 222, 102);
        p.show(shape, 8, 108, 216, 21, { color: "cable", size: 13 });
      }).ports({ input: "geometry", output: "object" }),
      readout(transform?.origin.map(n => words(n)).join("   ")).ports({ input: "transform" }),
      canvas(232, 38, p => {
        p.rect(0, 0, 232, 38, "glass");
        if (!material) return p.show(null, 0, 0, 232, 38);
        p.circle(116, 19, 15, material.tint, () => {
          if (material.image) p.show(material.image, 101, 4, 30, 30);
        });
        p.circle(116, 19, 15, ["#ffffff50", "#00000090", 45]);
        if (material.alpha !== "Cutout") p.show(material.alpha, 138, 0, 84, 38, { align: "end", color: "cable" });
      }).ports({ input: "material" }),
    );
  },
});
