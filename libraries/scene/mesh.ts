import { boolean, choice, input, node, number, output, setting, typeOf } from "@gemma/core";
import { atMost } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { viewSetting } from "./orbit.ts";
import { largest, surfaceOf } from "./primitives.ts";
import { Surface } from "./surface.ts";
import { viewer, type Dimension } from "./viewer.ts";
import { spotsShape } from "./places.ts";
import { preview } from "./copies-screen.ts";
import { portrait } from "./portrait.ts";
import { example, stitched } from "./stitch.ts";

const finest = 256, shapes = ["Box", "Sphere", "Plane", "Stitch"] as const, dimensions = ["width", "height", "depth"] as const;

const stepsOf = (divisions: number | null) => divisions === null ? null : Math.floor(divisions);
const sizesOf = (shape: string, read: (key: Dimension) => number | null | undefined) => dimensions.map((key, axis) =>
  shape === "Plane" && axis === 2 ? 0 : read(key) ?? null);

export default node({
  name: ({ shape }) => shape === "Stitch" ? "Stitch" : "Mesh", accent: "#8fd0ff",
  description: "A box, sphere, plane or surface stitched from rows of points",
  tags: ["geometry", "primitive", "solid", "3d", "box", "quad", "cube", "uv", "cuboid", "sphere", "ball", "ellipsoid", "plane", "card", "surface",
    "face", "normal", "triangles", "subdivide", "divisions", "stitch", "rows", "places", "ribbon", "skin"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/>
  </svg>`,
  settings: { shape: setting(choice(...shapes), "Box"), view: viewSetting },
  inputs: ({ shape }) => ({
    ...shape === "Stitch" && {
      points: input(spotsShape, null, "The places to join, one row after another."),
      columns: input(number({ min: 2, step: 1, span: [2, 64] }), 2, "How many places make one row, leaving out any unfinished row at the end."),
      closed: input(boolean({ names: ["Open", "Closed"] }), false, "Join the last point of each row back to the first."),
    },
    ...shape !== "Stitch" && {
      width: input(number(), 100, "How wide it is."),
      height: input(number(), 100, "How high it is."),
      ...["Box", "Sphere"].includes(shape) && { depth: input(number(), 100, "How deep it is.") },
      divisions: input(number({ min: 1, step: 1, span: [1, 32] }), 16, "How many pieces each side is cut into; more look smoother and bend better."),
    },
  }),
  outputs: { mesh: output(Surface, "The finished mesh.") },
  execute(given) {
    if (given.shape === "Stitch") {
      const { points, columns, closed } = given;
      return {
        mesh: points && columns != null && closed != null ? stitched(points, Math.floor(columns), closed) : null,
        picture: ({ view, columns, closed }, { mesh }) => {
          const shown = mesh ?? (!typeOf("points") && columns != null && closed != null && example(Math.floor(columns), closed));
          return shown && portrait([shown], view);
        },
      };
    }
    const { shape } = given, size = sizesOf(shape, key => given[key]);
    if (Math.max(...size.map(n => n ?? 0)) > largest) throw "The mesh is too large";
    const divisions = stepsOf(given.divisions ?? null);
    if (divisions !== null) atMost(divisions, finest, "divisions");
    return { mesh: surfaceOf(shape, size, divisions) };
  },
  display(given, { mesh, picture, error }) {
    const { shape, view } = given, flat = shape === "Plane";
    if (shape === "Stitch") return plate(
      preview(picture, !typeOf("points"), error).ports({ input: "points", output: "mesh" }),
      field("shape", { label: "" }), field("columns"), field("closed", { label: "" }),
    );
    return plate(
      viewer(view, mesh, flat, sizesOf(shape, key => given[key])), field("shape", { label: "" }),
      ...dimensions.map(key => (key !== "depth" || !flat) && field(key, { min: 0, step: 1 })),
      field("divisions", { max: finest }),
    );
  },
});
