import { brimOf, damaged, viewOf, type Field } from "./ply.ts";
import { dimensions, cut, kept, lined, pick, risen, roomFor, scanner, type Found } from "./scan.ts";

function expand(bytes: Uint8Array, length: number) {
  const out = new Uint8Array(length);
  let at = 0;
  for (let i = 0; i < bytes.length;) {
    const control = bytes[i++];
    if (control < 32) {
      const size = control + 1;
      if (i + size > bytes.length || at + size > length) throw damaged;
      out.set(bytes.subarray(i, i + size), at);
      i += size;
      at += size;
    } else {
      let size = control >> 5;
      if (size === 7) size += bytes[i++];
      const from = at - ((control & 31) << 8) - bytes[i++] - 1;
      if (i > bytes.length || from < 0 || at + size + 2 > length) throw damaged;
      for (let j = 0; j < size + 2; j++) out[at++] = out[from + j];
    }
  }
  if (at !== length) throw damaged;
  return out;
}

const types: Record<string, Field["kind"]> = {
  F4: ["getFloat32", 4], F8: ["getFloat64", 8], I1: ["getInt8", 1], I2: ["getInt16", 2], I4: ["getInt32", 4],
  U1: ["getUint8", 1], U2: ["getUint16", 2], U4: ["getUint32", 4],
};

export function readPcd(bytes: Uint8Array): Found {
  const header = Buffer.from(bytes.buffer, bytes.byteOffset, Math.min(bytes.length, 65536)).toString("latin1");
  const line = /^DATA[ \t]+(ascii|binary|binary_compressed)\s*?\n/im.exec(header);
  if (!line) throw "The PCD header needs a DATA line";
  const from = line.index + line[0].length, mode = line[1].toLowerCase(), compressed = mode === "binary_compressed";
  const words = new Map<string, string[]>();
  for (const row of header.slice(0, line.index).split("\n")) {
    const [key, ...values] = row.trim().split(/\s+/);
    words.set(key.toUpperCase(), values);
  }
  const total = Number(words.get("POINTS")?.[0] ?? (Number(words.get("WIDTH")?.[0]) * Number(words.get("HEIGHT")?.[0] ?? 1)));
  if (!Number.isSafeInteger(total) || total < 1 || total > 1e9) throw damaged;
  let stride = 0, width = 0;
  const fields = (words.get("FIELDS") ?? words.get("COLUMNS") ?? []).map((word, i) => {
    const name = word.toLowerCase(), kind = types[(words.get("TYPE")?.[i]?.toUpperCase() ?? "") + words.get("SIZE")?.[i]], count = Number(words.get("COUNT")?.[i] ?? 1);
    if (!kind || !Number.isInteger(count) || count < 1 || count > 4096) throw damaged;
    const field = { name, kind, offset: stride, index: width };
    stride += kind[1] * count;
    width += count;
    return field;
  });
  if (width > 4096) throw damaged;
  const find = (name: string) => fields.find(field => field.name === name);
  const axes = ["x", "y", "z"].map(find);
  if (!axes.every(axis => !!axis)) throw "The PCD needs x, y and z fields";
  const packed = find("rgba") ?? find("rgb"), colors = ["red", "green", "blue"].map(name => find(name) ?? find(name[0])), alpha = find("alpha") ?? find("a");
  const wanted = [...axes, ...packed ? [packed] : colors.every(c => !!c) ? colors : [], ...alpha ? [alpha] : []];
  const extra = dimensions(fields.map(field => field.name));
  wanted.push(...extra.map(f => fields[f.index]));
  const size = stride * total;
  roomFor(bytes.length + (compressed ? size : 0) + (144 + 16 * extra.length) * kept(total));
  let columns: Float64Array[];
  if (mode === "ascii") {
    const result = lined(scanner(bytes, from), total, wanted.map(f => f.index));
    if (result.whole < kept(total)) throw cut(pick(result.whole, total), total);
    columns = result.columns;
  } else {
    let data = viewOf(bytes.subarray(from));
    if (compressed) {
      if (data.getUint32(4, true) !== size || data.getUint32(0, true) > data.byteLength - 8) throw damaged;
      data = viewOf(expand(bytes.subarray(from + 8, from + 8 + data.getUint32(0, true)), size));
    }
    if (data.byteLength < size) throw cut(Math.floor(data.byteLength / stride), total);
    columns = wanted.map(field => {
      const { offset, kind: [method, wide] } = field;
      const read = field === packed && method === "getFloat32" ? "getUint32" : method;
      const col = new Float64Array(kept(total));
      for (let i = 0; i < col.length; i++) col[i] = data[read](compressed ? offset * total + wide * pick(i, total) : offset + stride * pick(i, total), true);
      return col;
    });
  }
  const values = columns.splice(columns.length - extra.length), attributes = Object.fromEntries(extra.map(({ name }, i) => [name, values[i]]));
  const place = columns.slice(0, 3), veil = alpha ? columns.pop()! : null, divisor = alpha && veil ? brimOf(alpha, [veil]) : 1;
  let opacity = veil?.map(n => n / divisor);
  if (packed) {
    const bits = new DataView(new ArrayBuffer(4)), float = mode === "ascii" && packed.kind[0] === "getFloat32";
    const data = float ? columns[3].map(v => { bits.setFloat32(0, v); return bits.getUint32(0); }) : columns[3];
    const paint = [16, 8, 0].map(shift => data.map(n => n >>> shift & 255));
    if (packed.name === "rgba") opacity = data.map(n => (n >>> 24) / 255);
    return { total, attributes, place, paint, opacity, whole: 255, up: risen };
  }
  const paint = columns.length === 6 ? columns.slice(3) : null;
  return { total, attributes, place, paint, opacity, whole: paint ? brimOf(colors[0]!, paint) : 1, up: risen };
}
