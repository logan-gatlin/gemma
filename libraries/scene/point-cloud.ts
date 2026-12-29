import { address, input, node, optional, output, points, signal, type ValueOf, type Vector3 } from "@gemma/core";
import { again, busy, fileName, plural, watchFile } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { field, plate, readout } from "@gemma/ui";
import { readCloud } from "./cloud-file.ts";
import { preview } from "./copies-screen.ts";
import { stampOf } from "./file-stamp.ts";
import { viewSetting } from "./orbit.ts";
import { whole } from "./places.ts";
import { portrait } from "./portrait.ts";

const { position, color, opacity } = whole, spots = { position, color: optional(color), opacity: optional(opacity) }, cloud = points(spots, "place");
interface Known { readonly file?: string | null; readonly stamp?: string; readonly places?: ValueOf<typeof cloud> | null; readonly total?: number; readonly half?: Vector3 }

async function open(path: string) {
  const { total, count, half, ...columns } = await readCloud(watchFile(fileName(path)), path.trim(), signal());
  const held = Object.entries(columns).filter(([, column]) => column);
  return { places: fromRecord(cloud, { length: count, ...Object.fromEntries(held) }), total, half };
}

export default node({
  name: "Point Cloud",
  description: "The colored points of a 3D scan, from a PLY, XYZ, PTS or LAS file",
  tags: ["scan", "scanner", "lidar", "laser", "photogrammetry", "gaussian splat", "splat", "3dgs", "dots", "ply", "xyz", "pts", "las", "point file in", "3d", "file", "open", "import", "load", "room", "survey"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="currentColor">
    <circle cx="9" cy="1.9" r="1.3"/><circle cx="5.7" cy="3.7" r="1"/><circle cx="12.3" cy="3.7" r="1"/><circle cx="2.6" cy="5.4" r="1.3"/><circle cx="15.4" cy="5.4" r="1.3"/>
    <circle cx="5.8" cy="7.2" r="1"/><circle cx="12.2" cy="7.2" r="1"/><circle cx="9" cy="9" r="1.3"/><circle cx="2.6" cy="9" r="1"/><circle cx="15.4" cy="9" r="1"/>
    <circle cx="2.6" cy="12.6" r="1.3"/><circle cx="15.4" cy="12.6" r="1.3"/><circle cx="9" cy="12.6" r="1"/><circle cx="5.7" cy="14.3" r="1"/><circle cx="12.3" cy="14.3" r="1"/><circle cx="9" cy="16.1" r="1.3"/>
  </svg>`,
  settings: { view: viewSetting },
  inputs: { file: input(address(".xyz,.pts,.las,.ply"), "", "The scan file, with Gaussian PLY splats read as dots with their base color and opacity.") },
  outputs: { places: output(cloud, "The points of the scan, centered and scaled so its longest side is 1000.") },
  async execute({ file }, { file: opened, stamp: old, places: known, total: all = 0, half: size = [0, 0, 0] }: Known) {
    if (!file?.trim()) return null;
    const asked = again() || file !== opened, stamp = await stampOf(watchFile(fileName(file)));
    const { places, total, half } = asked || !known || stamp !== old ? await open(file) : { places: known, total: all, half: size };
    return {
      places, total, half, stamp,
      picture: ({ view }, { places }) => places && portrait([places], view, { rim: 26, box: three(k => [-half[k], half[k]]) }),
    };
  },
  display(_, { places, picture, total = 0, error }) {
    const seen: ReturnType<typeof portrait> = places && picture;
    const count = places && (places.length < total ? `${places.length.toLocaleString("en")} of ${plural(total, "point")}` : plural(total, "point"));
    return plate(
      preview(seen, false, busy() ? null : error, { base: seen ? seen.center[1] - seen.half[1] : 0 }).ports({ output: "places" }),
      field("file"), readout(count, { color: "cable" }),
    );
  },
});
