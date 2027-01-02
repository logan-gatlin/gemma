import type { Address, Points, Vector3, Color } from "@gemma/core";
import { internal, endings, optional, plural, points, watched } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { field, plate, readout } from "@gemma/ui";
import { readCloud } from "./open-cloud.ts";
import { reader } from "./opened.ts";
import { preview } from "./copies-screen.ts";
import { hasSplats } from "./dots.ts";
import { home } from "./orbit.ts";
import { whole } from "./places.ts";
import { portrait } from "./portrait.ts";

const { position, color, opacity, rotation, scale } = whole;
const cloud = points({ position, color: optional(color), opacity: optional(opacity), splat: optional(scale), rotation: optional(rotation) }, "place");

const scans = reader(async (path, signal, file) => {
  const stamp = watched(path);
  const { total, count, half, files, ...columns } = await readCloud(stamp[0], file.trim(), signal);
  const held = Object.entries(columns).filter(([, column]) => column);
  return { files: [stamp, ...(files ?? []).map(path => watched(path))], places: fromRecord(cloud, { length: count, ...Object.fromEntries(held) }), total, half };
});

type Row = {
  /** A scan or Gaussian splats. */
  file: Address<".ply">;
};

type Result = {
  /** Points centered and scaled to 1000 on the longest side, with splat radii and rotation when present. */
  places: Points<{ position: Vector3; color?: Color; opacity?: number; splat?: Vector3; rotation?: Vector3 }>;
};

export default class PointCloud {
  static [internal] = { files: "Scans" };
  static meta = {
    name: "Point Cloud",
    description: "Open a 3D scan as colored points or Gaussian splats",
    tags: ["scan", "scanner", "lidar", "laser", "photogrammetry", "gaussian splat", "Gaussian splatting", "splatting", "splat", "3dgs", "dots", ...endings.Scans, "point file in", "3d", "file", "open", "import", "load", "room", "survey"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="currentColor">
      <circle cx="9" cy="1.9" r="1.3"/><circle cx="5.7" cy="3.7" r="1"/><circle cx="12.3" cy="3.7" r="1"/><circle cx="2.6" cy="5.4" r="1.3"/><circle cx="15.4" cy="5.4" r="1.3"/>
      <circle cx="5.8" cy="7.2" r="1"/><circle cx="12.2" cy="7.2" r="1"/><circle cx="9" cy="9" r="1.3"/><circle cx="2.6" cy="9" r="1"/><circle cx="15.4" cy="9" r="1"/>
      <circle cx="2.6" cy="12.6" r="1.3"/><circle cx="15.4" cy="12.6" r="1.3"/><circle cx="9" cy="12.6" r="1"/><circle cx="5.7" cy="14.3" r="1"/><circle cx="12.3" cy="14.3" r="1"/><circle cx="9" cy="16.1" r="1.3"/>
    </svg>`,
  };
  view = home;
  file: Address<".ply"> = "";

  async execute({ file }: Row): Promise<Result | undefined> {
    const data = await scans.open(this, file);
    if (data) return { places: data.places };
  }

  display({ file }: Partial<Row>) {
    const { places, total = 0, half } = scans.known(this, file) ?? {};
    const seen = places && portrait([places], this.view, { rim: 26, box: !half || hasSplats(places) ? undefined : three(k => [-half[k], half[k]]) });
    const unit = places && hasSplats(places) ? "splat" : "point";
    const count = places && (places.length < total ? `${places.length.toLocaleString("en")} of ${plural(total, unit)}` : plural(total, unit));
    return plate(
      preview(this, seen, false, { base: seen ? seen.center[1] - seen.half[1] : 0 }).ports({ output: "places" }),
      field("file"), readout(count, { color: "cable" }),
    );
  }
}
