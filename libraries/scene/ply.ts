type Tale = readonly [read: "getInt8" | "getUint8" | "getInt16" | "getUint16" | "getInt32" | "getUint32" | "getFloat32" | "getFloat64", size: number];
export interface Field { readonly name: string; readonly size?: Tale; readonly kind: Tale }
export interface Element { readonly name: string; readonly count: number; readonly fields: readonly Field[] }
export const damaged = "This file is damaged";
export const tints = [["red", "r", "diffuse_red"], ["green", "g", "diffuse_green"], ["blue", "b", "diffuse_blue"]] as const, veils = ["alpha", "a", "diffuse_alpha"] as const;
export const viewOf = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
export const seatOf = (fields: readonly Field[], names: readonly string[]) => names.map(name => fields.findIndex(field => !field.size && field.name === name)).find(seat => seat >= 0) ?? -1;
export function wholeOf(columns: readonly Iterable<number>[]) {
  let top = 0;
  for (const column of columns) for (const n of column) if (n > top) top = n;
  return top < 2 ? 1 : top <= 255 ? 255 : 65535;
}
export const brimOf = ({ kind: [, wide] }: Field, columns: readonly Iterable<number>[]) => wide === 1 ? 255 : wholeOf(columns);

const kinds: Readonly<Partial<Record<string, Tale>>> = {
  char: ["getInt8", 1], int8: ["getInt8", 1], uchar: ["getUint8", 1], uint8: ["getUint8", 1], short: ["getInt16", 2], int16: ["getInt16", 2], ushort: ["getUint16", 2], uint16: ["getUint16", 2],
  int: ["getInt32", 4], int32: ["getInt32", 4], uint: ["getUint32", 4], uint32: ["getUint32", 4], float: ["getFloat32", 4], float32: ["getFloat32", 4], double: ["getFloat64", 8], float64: ["getFloat64", 8],
};
const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);

export function openPly(bytes: Uint8Array) {
  const mark = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).indexOf("end_header"), from = bytes.indexOf(10, mark) + 1;
  if (mark < 0 || !from || text(bytes.subarray(0, 3)) !== "ply") throw damaged;
  const elements: { readonly name: string; readonly count: number; readonly fields: Field[] }[] = [];
  let format: string | undefined;
  const comments: string[] = [];
  for (const line of text(bytes.subarray(0, mark)).split(/\r?\n/)) {
    const [word, a, b, c, d] = line.trim().split(/\s+/);
    if (word === "format") format = a;
    if (word === "comment") comments.push(line);
    if (word === "element") elements.push({ name: a, count: Number(b), fields: [] });
    if (word !== "property") continue;
    const list = a === "list", kind = kinds[list ? c : a], own = elements.at(-1);
    if (!kind || !own || list && !kinds[b]) throw damaged;
    own.fields.push(list ? { name: d, size: kinds[b], kind } : { name: b, kind });
  }
  if (!elements.every(({ count }) => Number.isSafeInteger(count) && count >= 0)) throw damaged;
  if (!format || !["ascii", "binary_little_endian", "binary_big_endian"].includes(format)) throw "Use an ASCII or binary PLY file";
  return { comments, elements: elements as readonly Element[], from, written: format === "ascii", little: format === "binary_little_endian" };
}
