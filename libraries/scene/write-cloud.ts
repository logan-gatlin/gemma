import { clamp, type FileWriter } from "@gemma/core/internal.ts";
import { convert } from "./survey.ts";
import { attributes, none, roomFor, type Survey } from "./scan.ts";
import { writeSplats } from "./write-splats.ts";

type Values = Float32Array | Float64Array;
export interface Columns extends Partial<Record<typeof attributes[number], Values>> {
  readonly position: Values;
  readonly color?: Values | null;
  readonly opacity?: Values | null;
  readonly rotation?: Values;
  readonly splat?: Values;
  readonly scale?: Values;
  readonly survey?: Survey;
  readonly binary?: string;
}
const { min, max, round } = Math;
const byte = (v: number) => round(255 * clamp(v));

export function measure(columns: Columns) {
  const { position, color, opacity, splat, rotation, scale, survey } = columns, length = position.length / 3;
  const unit = 1 / (survey?.scale ?? 1), center = survey?.center ?? [0, 0, 0];
  if (!Number.isInteger(length) || !(unit > 0 && Number.isFinite(unit)) || !center.every(Number.isFinite)) throw "The point coordinates are invalid";
  const xyz = (i: number, k: number) => position[i * 3 + k] * unit + center[k];
  const colorWidth = color ? color.length / length : 0, scaleWidth = scale ? scale.length / length : 0;
  if (color && colorWidth !== 3 && colorWidth !== 4) throw "Each point needs red, green and blue values";
  if (splat && splat.length !== length * 3) throw "Each splat needs three radii";
  const tint = (i: number) => !color || Number.isNaN(color[i * colorWidth]) ? 0 : colorWidth === 4 ? clamp(color[i * 4 + 3]) : 1;
  const channel = (i: number, k: number) => {
    const strength = tint(i);
    return strength ? 1 + (color![i * colorWidth + k] - 1) * strength : 1;
  };
  const alpha = (i: number) => opacity && !Number.isNaN(opacity[i]) ? clamp(opacity[i]) : 1;
  const radius = (i: number, k: number) => {
    const factor = !scale || scaleWidth === 2 && k === 2 ? 1 : scaleWidth === 1 ? scale[i] : scale[i * scaleWidth + k];
    return splat![i * 3 + k] * unit * Math.abs(Number.isNaN(factor) ? 1 : factor);
  };
  const extra = attributes.filter(name => columns[name]), missing = new Set<string>();
  const value = (i: number, name: typeof attributes[number]) => {
    const n = columns[name]![i];
    if (Number.isNaN(n) && survey?.mixed) {
      missing.add(name);
      return name === "returnNumber" || name === "numberOfReturns" ? 1 : 0;
    }
    if (!Number.isFinite(n)) throw "A point is missing its " + name;
    return n;
  };
  const low = [Infinity, Infinity, Infinity], high = [-Infinity, -Infinity, -Infinity];
  let count = 0, hasAlpha = false, wide = false, painted = false;
  for (let i = 0; i < length; i++) {
    if (Number.isNaN(position[3 * i])) continue;
    for (let k = 0; k < 3; k++) {
      const p = xyz(i, k), c = channel(i, k);
      if (!Number.isFinite(p)) throw "A point has an invalid position";
      low[k] = min(low[k], p);
      high[k] = max(high[k], p);
      if (c < 0 || c > 1) wide = true;
    }
    if (alpha(i) < 1) hasAlpha = true;
    if (tint(i) > 0) painted = true;
    count++;
  }
  if (!count) throw none;
  const each = (write: (i: number, j: number) => void) => {
    for (let i = 0, j = 0; i < length; i++) if (!Number.isNaN(position[3 * i])) write(i, j++);
  };
  return { extra, value, missing, survey, count, each, xyz, channel, alpha, radius, low, high, rotation, planar: rotation?.length === length, hasAlpha, wide, painted, binary: columns.binary };
}
export type Points = ReturnType<typeof measure>;

function text(kind: string, { count, xyz, channel, alpha, each, painted, hasAlpha, extra, value }: Points) {
  const pts = kind === "pts", csv = kind === "csv", split = csv ? "," : " ";
  const parts: Buffer[] = [];
  let part = pts ? count + "\n" : csv ? "x,y,z" + (painted ? ",red,green,blue" : "") + (hasAlpha ? ",opacity" : "") + extra.map(name => "," + name).join("") + "\n" : "", size = 0;
  const flush = () => {
    size += part.length;
    roomFor(size * 2);
    parts.push(Buffer.from(part));
    part = "";
  };
  each(i => {
    part += xyz(i, 0) + split + -xyz(i, 2) + split + xyz(i, 1);
    if (pts) part += " 0";
    if (painted) for (let k = 0; k < 3; k++) part += split + (csv ? clamp(channel(i, k)) : byte(channel(i, k)));
    if (csv && hasAlpha) part += split + alpha(i);
    if (csv) for (const name of extra) part += "," + value(i, name);
    part += "\n";
    if (part.length >= 1 << 20) flush();
  });
  flush();
  return Buffer.concat(parts, size);
}

function points(kind: string, { count, xyz, channel, alpha, each, painted, hasAlpha, extra, value }: Points) {
  const ply = kind === "ply", colors = painted || !ply && hasAlpha;
  const fields = ["double x", "double y", "double z", ...colors ? ["uchar red", "uchar green", "uchar blue"] : [], ...hasAlpha ? ["uchar alpha"] : [], ...extra.map(name => "double " + name)];
  const more = (type: string) => (" " + type).repeat(extra.length);
  const header = ply ? "ply\nformat binary_little_endian 1.0\nelement vertex " + count + "\n" + fields.map(name => "property " + name + "\n").join("") + "end_header\n" :
    "# .PCD v0.7\nVERSION 0.7\nFIELDS x y z" + (colors ? hasAlpha ? " rgba" : " rgb" : "") + extra.map(name => " " + name).join("") + "\nSIZE 8 8 8" + (colors ? " 4" : "") + more("8") + "\nTYPE F F F" + (colors ? " U" : "") + more("F") + "\nCOUNT 1 1 1" + (colors ? " 1" : "") + more("1") + "\nWIDTH " + count + "\nHEIGHT 1\nVIEWPOINT 0 0 0 1 0 0 0\nPOINTS " + count + "\nDATA binary\n";
  const base = 24 + (ply ? Number(colors) * 3 + Number(hasAlpha) : Number(colors) * 4), stride = base + 8 * extra.length;
  roomFor(stride * count);
  const data = Buffer.alloc(header.length + stride * count);
  data.write(header);
  each((i, j) => {
    const at = header.length + j * stride;
    data.writeDoubleLE(xyz(i, 0), at);
    data.writeDoubleLE(ply ? xyz(i, 1) : -xyz(i, 2), at + 8);
    data.writeDoubleLE(ply ? xyz(i, 2) : xyz(i, 1), at + 16);
    if (colors) for (let k = 0; k < 3; k++) data[at + 24 + (ply ? k : 2 - k)] = byte(channel(i, k));
    if (hasAlpha) data[at + base - 1] = byte(alpha(i));
    for (let k = 0; k < extra.length; k++) data.writeDoubleLE(value(i, extra[k]), at + base + 8 * k);
  });
  return data;
}

async function survey(kind: string, { count, xyz, channel, each, painted, low, high, binary, extra, value, survey }: Points) {
  const crs = Buffer.from(survey?.crs ?? "", "hex");
  const laser = kind !== "e57", from = (laser ? 57 : 9) + crs.length, base = 24 + (painted ? laser ? 6 : 3 : 0), stride = base + extra.length * 8;
  roomFor(count * stride * 3);
  const data = Buffer.alloc(from + stride * count);
  data.writeUInt32LE(count);
  data[4] = Number(painted) | (survey?.adjusted ? 64 : 0);
  for (const name of extra) data[4] |= 2 << attributes.indexOf(name);
  data.writeUInt32LE(crs.length, 5);
  data.set(crs, 9);
  if (laser) for (let k = 0; k < 3; k++) {
    const axis = [0, 2, 1][k];
    data.writeDoubleLE(max(1e-9, (high[axis] - low[axis]) / 4e9), from - 48 + 16 * k);
    data.writeDoubleLE((high[axis] + low[axis]) / 2 * (k === 1 ? -1 : 1), from - 40 + 16 * k);
  }
  each((i, j) => {
    const at = from + stride * j;
    data.writeDoubleLE(xyz(i, 0), at);
    data.writeDoubleLE(-xyz(i, 2), at + 8);
    data.writeDoubleLE(xyz(i, 1), at + 16);
    for (let k = 0; k < extra.length; k++) {
      const name = extra[k], n = value(i, name);
      if (name !== "gpsTime" && (laser || name !== "intensity")) {
        const top = name === "intensity" ? 65535 : name === "classification" || !laser ? 255 : 15;
        if (!Number.isInteger(n) || n < 0 || n > top) throw "A point has an invalid " + name + " for " + kind.toUpperCase();
        if (name === "classification" ? n > 31 : name !== "intensity" && n > 7) data[4] |= 128;
      }
      data.writeDoubleLE(n, at + base + 8 * k);
    }
    if (painted) for (let k = 0; k < 3; k++) {
      const v = clamp(channel(i, k));
      if (laser) data.writeUInt16LE(round(v * 65535), at + 24 + 2 * k);
      else data[at + 24 + k] = byte(v);
    }
  });
  return convert(binary, [kind], data);
}

const encode: FileWriter<Columns> = async (kind, columns) => {
  const table = measure(columns);
  if (["splat", "ksplat", "spz", "sog"].includes(kind) || kind === "ply" && columns.splat) {
    if (!columns.splat) throw "Saving splats needs a radius for each point";
    return writeSplats(kind, table);
  }
  const warnings: string[] = [];
  if (columns.splat) warnings.push("splat sizes and rotations");
  if (table.hasAlpha && !["ply", "pcd", "csv"].includes(kind)) warnings.push("transparency");
  if (table.wide) warnings.push("colors outside the display range");
  const bytes = kind === "ply" || kind === "pcd" ? points(kind, table) : ["las", "laz", "e57"].includes(kind) ? await survey(kind, table) : text(kind, table);
  const omitted = warnings.length ? kind.toUpperCase() + " leaves out " + new Intl.ListFormat("en").format(warnings) : undefined;
  const filled = table.missing.size ? "Missing survey fields use zero and missing returns use one" : undefined;
  return { bytes, warning: [omitted, filled].filter(Boolean).join(". ") || undefined };
};
const write: FileWriter<Columns> = async (kind, columns, path) => {
  const result = await encode(kind, columns, path);
  const warnings = [result.warning];
  if (columns.survey?.mixed) warnings.push("These points come from different places. Saved in scene units without a coordinate system");
  else if (columns.survey?.crs && !["las", "laz", "e57"].includes(kind)) warnings.push(kind.toUpperCase() + " leaves out the coordinate system");
  if ((!["las", "laz", "e57", "csv", "pcd", "ply"].includes(kind) || kind === "ply" && columns.splat) && attributes.some(name => columns[name])) warnings.push("Survey attributes were left out");
  return { ...result, warning: warnings.filter(Boolean).join(". ") || undefined };
};
export default write;
