import { address, input, node, optional, output, points, signal, type ValueOf, type Vector3 } from "@gemma/core";
import { again, busy, fileName, plural, watchFile } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { field, plate, readout } from "@gemma/ui";
import { readCloud } from "./cloud-file.ts";
import { preview } from "./copies-screen.ts";
import { hasSplats } from "./dots.ts";
import { stampOf } from "./file-stamp.ts";
import { viewSetting } from "./orbit.ts";
import { whole } from "./places.ts";
import { portrait } from "./portrait.ts";

const { position, color, opacity, rotation, scale } = whole;
const cloud = points({ position, color: optional(color), opacity: optional(opacity), splat: optional(scale), rotation: optional(rotation) }, "place");
interface Known { readonly file?: string | null; readonly stamp?: string; readonly places?: ValueOf<typeof cloud> | null; readonly total?: number; readonly half?: Vector3 }

async function open(path: string) {
  const { total, count, half, ...columns } = await readCloud(watchFile(fileName(path)), path.trim(), signal());
  const held = Object.entries(columns).filter(([, column]) => column);
  return { places: fromRecord(cloud, { length: count, ...Object.fromEntries(held) }), total, half };
}

export default node({
  name: "Point Cloud",
  description: "Open a 3D scan as colored points or Gaussian splats",
  tags: ["scan", "scanner", "lidar", "laser", "photogrammetry", "gaussian splat", "Gaussian splatting", "splatting", "splat", "3dgs", "dots", "ply", "xyz", "pts", "las", "point file in", "3d", "file", "open", "import", "load", "room", "survey"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="currentColor">
    <circle cx="9" cy="1.9" r="1.3"/><circle cx="5.7" cy="3.7" r="1"/><circle cx="12.3" cy="3.7" r="1"/><circle cx="2.6" cy="5.4" r="1.3"/><circle cx="15.4" cy="5.4" r="1.3"/>
    <circle cx="5.8" cy="7.2" r="1"/><circle cx="12.2" cy="7.2" r="1"/><circle cx="9" cy="9" r="1.3"/><circle cx="2.6" cy="9" r="1"/><circle cx="15.4" cy="9" r="1"/>
    <circle cx="2.6" cy="12.6" r="1.3"/><circle cx="15.4" cy="12.6" r="1.3"/><circle cx="9" cy="12.6" r="1"/><circle cx="5.7" cy="14.3" r="1"/><circle cx="12.3" cy="14.3" r="1"/><circle cx="9" cy="16.1" r="1.3"/>
  </svg>`,
  settings: { view: viewSetting },
  inputs: { file: input(address(".xyz,.pts,.las,.ply,.splat"), "", "A PLY, XYZ, PTS or LAS scan, or Gaussian splats in PLY or SPLAT format.") },
  outputs: { places: output(cloud, "Points centered and scaled to 1000 on the longest side, with splat radii and rotation when present.") },
  async execute({ file }, { file: opened, stamp: old, places: known, total: all = 0, half: size = [0, 0, 0] }: Known) {
    if (!file?.trim()) return null;
    const asked = again() || file !== opened, stamp = await stampOf(watchFile(fileName(file)));
    const { places, total, half } = asked || !known || stamp !== old ? await open(file) : { places: known, total: all, half: size };
    return {
      places, total, half, stamp,
      picture: ({ view }, { places }) => places && portrait([places], view, { rim: 26, box: hasSplats(places) ? undefined : three(k => [-half[k], half[k]]) }),
    };
  },
  display(_, { places, picture, total = 0, error }) {
    const seen: ReturnType<typeof portrait> = places && picture;
    const unit = places && hasSplats(places) ? "splat" : "point";
    const count = places && (places.length < total ? `${places.length.toLocaleString("en")} of ${plural(total, unit)}` : plural(total, unit));
    return plate(
      preview(seen, false, busy() ? null : error, { base: seen ? seen.center[1] - seen.half[1] : 0 }).ports({ output: "places" }),
      field("file"), readout(count, { color: "cable" }),
    );
  },
});
