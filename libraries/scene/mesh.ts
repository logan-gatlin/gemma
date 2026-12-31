import type { Kind, Mesh as Geometry, Names, Range, Span, Step, Vector2, Vector3 } from "@gemma/core";
import { atMost, plugged } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { home } from "./orbit.ts";
import { surfaceOf } from "./primitives.ts";
import { viewer, type Dimension } from "./viewer.ts";
import type { Spots } from "./places.ts";
import { preview } from "./copies-screen.ts";
import { portrait } from "./portrait.ts";
import { example, stitched } from "./stitch.ts";

const finest = 256, shapes = ["Box", "Sphere", "Plane", "Stitch"] as const, dimensions = ["width", "height", "depth"] as const;

const sizesOf = (shape: string, read: (key: Dimension) => number | null | undefined) => dimensions.map((key, axis) =>
  shape === "Plane" && axis === 2 ? 0 : read(key) ?? null);

type Surface = Geometry<{ position: Kind<Vector3>; normal: Kind<Vector3>; uv: Kind<Vector2>; face: Kind<number> }>;
type Row = {
  /** The places to join, one row after another. */
  points: Spots | undefined;
  /** How many places make one row, leaving out any unfinished row at the end. */
  columns: Range<2> & Step<1> & Span<2, 64>;
  /** Join the last point of each row back to the first. */
  closed: boolean & Names<["Open", "Closed"]>;
  /** How wide it is. */
  width: number;
  /** How high it is. */
  height: number;
  /** How deep it is. */
  depth: number;
  /** How many pieces each side is cut into; more look smoother and bend better. */
  divisions: Range<1> & Step<1> & Span<1, 32>;
};

type Result = {
  /** The finished mesh. */
  mesh: Surface;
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

  execute({ points, columns, closed, width, height, depth, divisions }: Row): Result | undefined {
    const { shape } = this;
    if (shape === "Stitch") {
      if (!points) return;
      const mesh = stitched(points, Math.floor(columns), closed);
      if (mesh) return { mesh };
      return;
    }
    const steps = Math.floor(divisions);
    atMost(steps, finest, "divisions");
    return { mesh: surfaceOf(shape, [width, height, shape === "Plane" ? 0 : depth], steps) };
  }

  display(given: Partial<Row>, result?: Result) {
    const mesh = result?.mesh;
    const { shape, view } = this, flat = shape === "Plane";
    if (shape === "Stitch") {
      const { columns, closed } = given, unwired = !plugged("points");
      const shown = mesh ?? (unwired && columns !== undefined && closed !== undefined ? example(Math.floor(columns), closed) : null);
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
