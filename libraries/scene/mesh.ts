import { all, type Kind, type Mesh as Geometry, type Names, type Range, type Span, type Step, type Vector2, type Vector3 } from "@gemma/core";
import { atMost, plugged } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { home } from "./orbit.ts";
import { largest, surfaceOf } from "./primitives.ts";
import { viewer, type Dimension } from "./viewer.ts";
import type { Spots } from "./places.ts";
import { preview } from "./copies-screen.ts";
import { portrait } from "./portrait.ts";
import { example, stitched } from "./stitch.ts";

const finest = 256, shapes = ["Box", "Sphere", "Plane", "Stitch"] as const, dimensions = ["width", "height", "depth"] as const;

const stepsOf = (divisions: number | null) => divisions === null ? null : Math.floor(divisions);
const sizesOf = (shape: string, read: (key: Dimension) => number | null | undefined) => dimensions.map((key, axis) =>
  shape === "Plane" && axis === 2 ? 0 : read(key) ?? null);

type Surface = Geometry<{ position: Kind<Vector3>; normal: Kind<Vector3>; uv: Kind<Vector2>; face: Kind<number> }>;
type Row = {
  /** The places to join, one row after another. */
  points: Spots | null;
  /** How many places make one row, leaving out any unfinished row at the end. */
  columns: Range<2> & Step<1> & Span<2, 64> | null;
  /** Join the last point of each row back to the first. */
  closed: boolean & Names<["Open", "Closed"]> | null;
  /** How wide it is. */
  width: number | null;
  /** How high it is. */
  height: number | null;
  /** How deep it is. */
  depth: number | null;
  /** How many pieces each side is cut into; more look smoother and bend better. */
  divisions: Range<1> & Step<1> & Span<1, 32> | null;
};

type Result = {
  /** The finished mesh. */
  mesh: Surface | null;
};

export default class Mesh {
  static meta = {
    name: "Mesh", accent: "#8fd0ff",
    description: "A box, sphere, plane or surface stitched from rows of points",
    tags: ["geometry", "primitive", "solid", "3d", "box", "quad", "cube", "uv", "cuboid", "sphere", "ball", "ellipsoid", "plane", "card", "surface",
      "face", "normal", "triangles", "subdivide", "divisions", "stitch", "rows", "places", "ribbon", "skin"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/>
    </svg>`,
  };
  shape: typeof shapes[number] = "Box";
  view = home;
  columns: Range<2> & Step<1> & Span<2, 64> = 2;
  closed: boolean & Names<["Open", "Closed"]> = false;
  width = 100;
  height = 100;
  depth = 100;
  divisions: Range<1> & Step<1> & Span<1, 32> = 16;

  execute(given: readonly Row[]): Result[] {
    const { shape } = this;
    if (shape === "Stitch") return given.map(({ points, columns, closed }) => ({
      mesh: points && columns !== null && closed !== null ? stitched(points, Math.floor(columns), closed) : null,
    }));
    return given.map(row => {
      const size = sizesOf(shape, key => row[key]);
      if (Math.max(...size.map(n => n ?? 0)) > largest) throw "The mesh is too large";
      const divisions = stepsOf(row.divisions);
      if (divisions !== null) atMost(divisions, finest, "divisions");
      return { mesh: surfaceOf(shape, size, divisions) };
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Mesh>(), mesh = outputs[index]?.mesh;
    const { shape, view } = this, flat = shape === "Plane";
    if (shape === "Stitch") {
      const { columns, closed } = given, unwired = !plugged("points");
      const shown = mesh ?? (outputs[index] && unwired && columns !== null && closed !== null ? example(Math.floor(columns), closed) : null);
      return plate(
        preview(this, shown && portrait([shown], view), unwired).ports({ input: "points", output: "mesh" }),
        field("shape", { label: "" }), field("columns"), field("closed", { label: "" }),
      ).hide("width").hide("height").hide("depth").hide("divisions");
    }
    const card = plate(
      viewer(this, mesh, flat, sizesOf(shape, key => given[key])), field("shape", { label: "" }),
      ...dimensions.map(key => (key !== "depth" || !flat) && field(key, { min: 0, step: 1 })),
      field("divisions", { max: finest }),
    ).hide("points").hide("columns").hide("closed");
    return flat ? card.hide("depth") : card;
  }
}
