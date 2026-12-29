import { seatOf, viewOf, type Element } from "./ply.ts";

const { SQRT2, sqrt } = Math;
const attributes = ["packed_position", "packed_color", "packed_scale", "packed_rotation"];
const spans = ["", "scale_", "color_"].flatMap(prefix => ["min_", "max_"].flatMap(end =>
  prefix === "color_" ? ["r", "g", "b"].map(channel => end + channel) : ["x", "y", "z"].map(axis => end + prefix + axis)));
const wrong = "This packed PLY needs the chunk bounds and all four packed fields from SuperSplat";

export function unpack(chunk: Element | undefined, vertex: Element, little: boolean) {
  if (!chunk || chunk.name !== "chunk" || chunk.count !== Math.ceil(vertex.count / 256) ||
    chunk.fields.some(field => field.size || field.kind[0] !== "getFloat32") ||
    vertex.fields.some(field => field.size || field.kind[0] !== "getUint32")) throw wrong;
  const bounds = spans.map(name => seatOf(chunk.fields, [name])), fields = attributes.map(name => seatOf(vertex.fields, [name]));
  if (bounds.slice(0, 12).includes(-1) || bounds.slice(12).includes(-1) && bounds.slice(12).some(i => i >= 0) || fields.includes(-1)) throw wrong;
  const length = 4 * chunk.fields.length * chunk.count;
  return { length, open(bytes: Uint8Array) {
    const limits = viewOf(bytes);
    let last = -1;
    const ranges = new Float64Array(18);
    return (into: Float64Array, view: DataView, at: number, i: number) => {
      const block = i >> 8;
      if (last !== block) {
        for (let k = 0; k < 18; k++) ranges[k] = bounds[k] < 0 ? Number(k >= 15) : limits.getFloat32(4 * (block * chunk.fields.length + bounds[k]), little);
        last = block;
      }
      const p = view.getUint32(at + fields[0] * 4, little), c = view.getUint32(at + fields[1] * 4, little);
      const s = view.getUint32(at + fields[2] * 4, little), q = view.getUint32(at + fields[3] * 4, little);
      for (let k = 0; k < 3; k++) {
        const shift = k === 0 ? 21 : k === 1 ? 11 : 0, mask = k === 1 ? 1023 : 2047;
        into[k] = ranges[k] + (ranges[k + 3] - ranges[k]) * ((p >>> shift) & mask) / mask;
        into[k + 3] = ranges[k + 12] + (ranges[k + 15] - ranges[k + 12]) * ((c >>> (24 - 8 * k)) & 255) / 255;
        into[k + 7] = ranges[k + 6] + (ranges[k + 9] - ranges[k + 6]) * ((s >>> shift) & mask) / mask;
      }
      into[6] = (c & 255) / 255;
      const largest = q >>> 30;
      let square = 1;
      for (let k = 0, shift = 20; k < 4; k++) if (k !== largest) {
        const part = (((q >>> shift) & 1023) / 1023 - 0.5) * SQRT2;
        into[10 + k] = part;
        square -= part * part;
        shift -= 10;
      }
      into[10 + largest] = sqrt(square);
    };
  } };
}
