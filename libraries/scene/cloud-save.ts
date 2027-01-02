import { scanFile, type WriteJob } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { isTable, surveyOf } from "./places.ts";
import { numbersOf } from "./moved.ts";
import { attributes } from "./scan.ts";
import type { Columns } from "./write-cloud.ts";

export function saveCloud(value: unknown, ending: string): WriteJob {
  if (!value || typeof value !== "object" || !isTable(value) || !about(value).points.position) throw "Connect points with a position to save a scan";
  const { length, points } = about(value);
  if (!length) throw "There are no points to save";
  if (points.position?.length !== 3) throw "Saving a scan needs three coordinates per point";
  if (["splat", "ksplat", "spz", "sog"].includes(ending) && !points.splat) throw "These points have no splat radii. Save them as PLY";
  const columns = Object.fromEntries(["color", "opacity", "splat", "rotation", "scale", ...attributes].filter(name => points[name]).map(name => [name, numbersOf(value, name)]));
  const data: Columns = { position: numbersOf(value, "position"), ...columns, ...surveyOf(value), binary: scanFile() };
  return { writer: new URL("./write-cloud.ts", import.meta.url), value: data };
}
