import { clamp, light } from "@gemma/core/internal.ts";
import { openFile } from "@gemma/graphics/image-file.ts";
import type { Splats } from "./splat-file.ts";
import { readPcd } from "./pcd.ts";
import { unpack } from "./packed-ply.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { anglesOf, axesOf } from "./orientation.ts";
import { brimOf, damaged, openPly, seatOf, tints, veils, viewOf, wholeOf, type Element, type Field } from "./ply.ts";
import { dimensions, cut, kept, lined, long, none, pick, readPtx, readText, risen, roomFor, scanner, upright, type Found, type Cloud } from "./scan.ts";
export type { Cloud } from "./scan.ts";

type Column = Float64Array;
const { ceil, exp, floor, hypot, max, min } = Math, dc = 1 / Math.sqrt(4 * Math.PI);
const shared = (size: number) => new Float64Array(new SharedArrayBuffer(size * 8));

function strided(view: DataView, from: number, stride: number, total: number, little: boolean) {
  const count = max(0, floor((view.byteLength - from) / stride));
  if (count < total) throw cut(count, total);
  return ([read, size]: Field["kind"], offset: number) => {
    const column = new Float64Array(kept(total));
    if (offset + size > stride) throw damaged;
    for (let i = 0; i < column.length; i++) column[i] = view[read](from + offset + stride * pick(i, total), little);
    return column;
  };
}

function pastElement(view: DataView | undefined, little: boolean, at: number, { count, fields }: Element) {
  if (!fields.some(({ size }) => size)) return at + count * fields.reduce((sum, { kind }) => sum + kind[1], 0);
  if (!view) throw "Move vertices before lists in this Gaussian PLY";
  for (let i = 0; i < count; i++) for (const { size, kind: [, wide] } of fields) at += size ? size[1] + view[size[0]](at, little) * wide : wide;
  return at;
}

const paintAt: Readonly<Partial<Record<number, number>>> = { 2: 20, 3: 28, 5: 28, 7: 30, 8: 30, 10: 30 };
function readLas(bytes: Uint8Array): Found {
  if (bytes.length < 227 || String.fromCharCode(...bytes.subarray(0, 4)) !== "LASF") throw damaged;
  const view = viewOf(bytes), form = view.getUint8(104), stride = view.getUint16(105, true), minor = view.getUint8(25);
  if (form & 0xc0) throw damaged;
  const total = (minor > 3 && bytes.length >= 255 && Number(view.getBigUint64(247, true))) || view.getUint32(107, true);
  if (!total) throw none;
  if (form > 10 || stride < 20) throw damaged;
  const extended = form >= 6, timed = extended || [1, 3, 4, 5].includes(form);
  const header = view.getUint16(94, true), start = view.getUint32(96, true), records = view.getUint32(100, true);
  let crs = "";
  const projections = (at: number, count: number, long: boolean) => {
    if (count > 16384) throw damaged;
    for (let i = 0; i < count; i++) {
      const id = view.getUint16(at + 18, true), size = long ? Number(view.getBigUint64(at + 20, true)) : view.getUint16(at + 20, true);
      const first = at + (long ? 60 : 54), end = first + size;
      if (end > (long ? bytes.length : start)) throw damaged;
      if ([2111, 2112, 34735, 34736, 34737].includes(id) && String.fromCharCode(...bytes.subarray(at + 2, at + 17)) === "LASF_Projection") {
        if (size + crs.length / 2 > 1048576) throw "The scan coordinate system is too large";
        const data = Buffer.alloc(6 + size);
        viewOf(data).setUint16(0, id, true);
        viewOf(data).setUint32(2, size, true);
        data.set(bytes.subarray(first, end), 6);
        crs += data.toString("hex");
      }
      at = end;
    }
  };
  projections(header, records, false);
  if (minor >= 4 && header >= 375) projections(Number(view.getBigUint64(235, true)), view.getUint32(243, true), true);
  roomFor(bytes.length + kept(total) * (timed ? 192 : 176));
  const column = strided(view, view.getUint32(96, true), stride, total, true), at = paintAt[form];
  const place = three(k => {
    const scale = view.getFloat64(131 + 8 * k, true), offset = view.getFloat64(155 + 8 * k, true);
    return column(["getInt32", 4], 4 * k).map(n => n * scale + offset);
  });
  const paint = at === undefined ? null : three(k => column(["getUint16", 2], at + 2 * k));
  const returns = column(["getUint8", 1], 14), bits = extended ? 4 : 3, mask = (1 << bits) - 1;
  const classification = column(["getUint8", 1], extended ? 16 : 15);
  if (!extended) for (let i = 0; i < classification.length; i++) classification[i] &= 31;
  const attributes = { intensity: column(["getUint16", 2], 12), classification, returnNumber: returns.map(n => n & mask),
    numberOfReturns: returns.map(n => n >> bits & mask), ...timed && { gpsTime: column(["getFloat64", 8], extended ? 22 : 20) } };
  return { total, place, attributes, crs, adjusted: !!(view.getUint16(6, true) & 1), paint, whole: paint && String.fromCharCode(...bytes.subarray(58, 63)) !== "Gemma" ? max(255, wholeOf(paint)) : 65535, up: risen };
}

function boxOf(place: readonly Column[], stride = 1) {
  const spans = place.map(column => {
    let low = Infinity, high = -Infinity;
    for (let i = 0; i < column.length; i += stride) low = min(low, column[i]), high = max(high, column[i]);
    return [low, high];
  });
  const step = max(stride, floor(place[0].length / stride / 50_000) * stride), size = (spans: readonly (readonly number[])[]) => max(...spans.map(([low, high]) => high - low));
  const inner = place.map(column => {
    const some = Float64Array.from({ length: floor(ceil(column.length / stride) * stride / step) }, (_, i) => column[i * step]).sort(), rim = floor(some.length / 100);
    return [some[rim], some[some.length - 1 - rim]];
  });
  return size(inner) > 0 && size(spans) > 4 * size(inner) ? inner : spans;
}

function settle({ total, attributes, crs, adjusted, place: raw, paint, whole = paint ? wholeOf(paint) : 1, opacity: veil, up = upright }: Found): Cloud {
  const good = raw[0].map((_, i) => Number(raw.every(column => Number.isFinite(column[i])))), count = good.reduce((sum, n) => sum + n, 0);
  if (!count) throw none;
  const only = (column: Column) => count < column.length ? column.filter((_, i) => good[i]) : column;
  const place = raw.map(only), box = boxOf(place), side = max(...box.map(([low, high]) => high - low)), scale = side > 0 ? long / side : 1;
  const position = shared(3 * count);
  up.forEach(([axis, sign], k) => {
    const column = place[axis], middle = (box[axis][0] + box[axis][1]) / 2;
    for (let i = 0; i < count; i++) position[3 * i + k] = (column[i] - middle) * scale * sign;
  });
  const color = paint ? shared(4 * count).fill(1) : null;
  if (color) paint?.map(only).forEach((column, k) => {
    for (let i = 0; i < count; i++) color[4 * i + k] = clamp(column[i] / whole || 0);
  });
  const opacity = veil && shared(count);
  if (veil && opacity) {
    const values = only(veil);
    for (let i = 0; i < count; i++) opacity[i] = clamp(values[i]);
  }
  const center = three(k => (box[up[k][0]][0] + box[up[k][0]][1]) / 2 * up[k][1]);
  const extra = Object.fromEntries(Object.entries(attributes ?? {}).map(([name, column]) => {
    const data = shared(count);
    data.set(only(column));
    return [name, data];
  }));
  return { ...extra, survey: { center, scale, ...crs && { crs }, ...adjusted && { adjusted } }, total: total - raw[0].length + count, count, half: three(k => (box[up[k][0]][1] - box[up[k][0]][0]) / 2 * scale), position, color, opacity: opacity?.some(n => n < 1) ? opacity : null };
}

const names = ["x", "y", "z", "f_dc_0", "f_dc_1", "f_dc_2", "opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"];
type RecordAt = (row: Float64Array, view: DataView, at: number, index: number) => void;
const splatRecord: RecordAt = (row, view, at) => {
  for (let k = 0; k < 3; k++) {
    row[k] = view.getFloat32(at + 4 * k, true);
    row[k + 7] = view.getFloat32(at + 12 + 4 * k, true);
  }
  for (let k = 0; k < 4; k++) {
    row[k + 3] = view.getUint8(at + 24 + k) / 255;
    row[k + 10] = view.getUint8(at + 28 + k) - 128;
  }
};

async function vertices({ size, slice, resident }: Awaited<ReturnType<typeof openFile>>, ply: boolean, custom?: Splats): Promise<Cloud> {
  const header = ply ? openPly(await slice(0, min(size, 1 << 20))) : undefined;
  let total = size / 32, stride = 32, from = 0, decode = splatRecord, linear = false, packed = false;
  if (custom) total = custom.total;
  else if (!header && (!size || size % stride)) throw "A SPLAT file needs one complete 32-byte record per point";
  let text: ReturnType<typeof scanner> | undefined, shaped = true, alpha = true;
  if (header) {
    const { elements, little, written, comments } = header, vertex = elements.find(element => element.name === "vertex");
    if (!vertex || !vertex.count) throw none;
    total = vertex.count;
    const { fields } = vertex, indices = names.map(name => seatOf(fields, [name]));
    packed = fields.some(field => field.name.startsWith("packed_"));
    shaped = packed || indices.slice(7).some(i => i >= 0);
    if (fields.some(field => field.size)) throw "A point needs one number per vertex field";
    const dc = indices.slice(3, 6), plain = !shaped && dc.includes(-1);
    if (plain && dc.some(i => i >= 0)) throw "This PLY needs all three f_dc color fields";
    if (!shaped && indices.slice(0, 3).includes(-1)) throw damaged;
    if (!shaped) {
      alpha = indices[6] >= 0;
      indices.length = alpha ? 7 : 6;
    }
    if (!plain) {
      const metadata = comments.filter(line => /colou?r|transfer|gamma|primaries|hlg/i.test(line)).join(" ");
      if (/hlg|hybrid.log.gamma|rec.?2020|bt.?2020|display.?p3/i.test(metadata)) throw "This scan uses HLG or wide color primaries. Export it in sRGB";
      linear = /\blinear\b/i.test(metadata);
    }
    from = header.from;
    const offsets: number[] = [];
    stride = 0;
    for (const { kind } of fields) offsets.push(stride), stride += kind[1];
    if (packed) {
      if (written || vertex !== elements[1]) throw "Use a binary SuperSplat PLY with chunk bounds before its vertices";
      const chunks = unpack(elements[0], vertex, little);
      if (from + chunks.length + total * stride > size) throw cut(max(0, floor((size - from - chunks.length) / stride)), total);
      roomFor(max(resident, chunks.length) + 112 * kept(total));
      decode = chunks.open(await slice(from, chunks.length));
      from += chunks.length;
    } else {
      if (shaped && indices.includes(-1)) throw "This Gaussian PLY is missing " + names.filter((_, k) => indices[k] < 0).join(", ");
      const before = elements.slice(0, elements.indexOf(vertex));
      if (total > size - from) throw damaged;
      if (written || plain) roomFor(size + kept(total) * 112);
      const body = plain && !written ? viewOf(await slice()) : undefined;
      if (written) {
        text = scanner(await slice(from, size - from));
        for (let i = before.reduce((n, element) => n + element.count, 0); i && text.row(); i--) text.pass();
      } else for (const element of before) from = pastElement(body, little, from, element);
      if (plain) {
        const paint = tints.map(names => seatOf(fields, names)), veil = seatOf(fields, veils), painted = !paint.includes(-1);
        const extra = dimensions(fields.map(field => field.name));
        roomFor(size + kept(total) * (112 + 16 * extra.length));
        const wanted = [...indices.slice(0, 3), ...painted ? paint : [], ...veil < 0 ? [] : [veil], ...extra.map(f => f.index)];
        let columns: readonly Column[];
        if (text) {
          const read = lined(text, total, wanted);
          if (read.whole < kept(total)) throw cut(pick(read.whole, total), total);
          columns = read.columns;
        } else {
          const column = strided(body!, from, stride, total, little);
          columns = wanted.map(i => column(fields[i].kind, offsets[i]));
        }
        const colors = painted ? columns.slice(3, 6) : null, opacity = veil < 0 ? null : columns[painted ? 6 : 3];
        const clear = opacity ? brimOf(fields[veil], [opacity]) : 1;
        const attributes = Object.fromEntries(extra.map(({ name }, i) => [name, columns[columns.length - extra.length + i]]));
        return settle({ total, attributes, place: columns.slice(0, 3), paint: colors, whole: colors ? brimOf(fields[paint[0]], colors) : 1, opacity: opacity?.map(n => n / clear) });
      }
      if (text) {
        const seats = fields.map((_, k) => indices.indexOf(k)), scan = text;
        decode = (row, _, _at, i) => {
          if (!scan.row()) throw cut(i, total);
          for (const seat of seats) {
            if (!scan.more()) throw cut(i, total);
            const n = scan.number();
            if (seat >= 0) row[seat] = n;
          }
          scan.pass();
        };
      } else {
        decode = (row, view, at) => {
          for (let k = 0; k < indices.length; k++) {
            const j = indices[k];
            row[k] = view[fields[j].kind[0]](at + offsets[j], little);
          }
        };
      }
    }
  }
  if (!custom && !text && total > floor((size - from) / stride)) throw cut(max(0, floor((size - from) / stride)), total);
  const count = kept(total), batch = max(1, floor(4 * 2 ** 20 / stride));
  roomFor(112 * count + max(resident, stride * min(batch, total)));
  const position = shared(3 * count), color = shared(4 * count), opacity = alpha ? shared(count) : null;
  const splat = shaped ? shared(3 * count) : undefined, rotation = shaped ? shared(3 * count) : undefined, row = new Float64Array(shaped ? 14 : alpha ? 7 : 6), q = new Float64Array(4), way = new Float64Array(9);
  let view: DataView = new DataView(new ArrayBuffer(0)), first = 0, end = 0, passed = 0;
  for (let i = 0; i < count; i++) {
    const index = pick(i, total);
    if (custom) custom.decode(row, index);
    else if (text) {
      while (passed < index && text.row()) text.pass(), passed++;
      passed++;
    } else if (index >= end) {
      first = index;
      end = min(total, index + batch);
      view = viewOf(await slice(from + first * stride, (end - first) * stride));
    }
    if (!custom) decode(row, view, (index - first) * stride, index);
    for (let k = 0; k < row.length; k++) if (!Number.isFinite(row[k])) throw `Splat ${index + 1} has an invalid ${names[k]}`;
    for (let k = 0; k < 3; k++) {
      position[3 * i + k] = k ? -row[k] : row[k];
      const c = max(0, header && !packed ? 0.5 + dc * row[k + 3] : row[k + 3]);
      color[4 * i + k] = linear ? light.display(c) : c;
      if (splat) splat[3 * i + k] = header ? exp(row[k + 7]) : row[k + 7];
    }
    if (!header && !(row[7] || row[8] || row[9])) throw `Splat ${index + 1} has no size`;
    color[4 * i + 3] = 1;
    if (opacity) opacity[i] = header && !packed ? 1 / (1 + exp(-row[6])) : row[6];
    if (!rotation) continue;
    const norm = hypot(row[10], row[11], row[12], row[13]);
    if (!norm || !Number.isFinite(norm)) throw `Splat ${index + 1} has an invalid rotation`;
    q[0] = row[11] / norm;
    q[1] = -row[12] / norm;
    q[2] = -row[13] / norm;
    q[3] = row[10] / norm;
    axesOf(q, 0, way);
    anglesOf(way, rotation, 3 * i);
  }
  const box = boxOf(three(k => position.subarray(k)), 3), side = max(...box.map(([low, high]) => high - low)), scale = side > 0 ? long / side : 1;
  const middle = box.map(([low, high]) => (low + high) / 2);
  for (let i = 0; i < position.length; i++) {
    position[i] = (position[i] - middle[i % 3]) * scale;
    if (!splat) continue;
    splat[i] *= scale;
    if (!(splat[i] >= 0 && splat[i] < 1e15)) throw `Splat ${floor(i / 3) + 1} has an invalid scale`;
  }
  return { files: custom?.files, survey: { center: three(k => middle[k]), scale }, total, count, position, splat, rotation, color, opacity, half: three(k => (box[k][1] - box[k][0]) * scale / 2) };
}

export async function openScan(file: string, codecs: () => typeof import("./scan-codecs.ts").codecs, binary?: string) {
  const source = await openFile(file, undefined, roomFor);
  const input = binary ? { size: source.size, resident: 0, async slice(at = 0, length = source.size) {
    roomFor(length);
    return Buffer.from(await Bun.file(file).slice(at, at + length).arrayBuffer());
  } } : source;
  const head = await input.slice(0, min(input.size, 65536)), start = head.toString("latin1");
  const binaryData = /[\x00-\x08\x0e-\x1f]/.test(start);
  if (/^ply\s/.test(start)) return vertices(input, true);
  if (!binaryData && start.trimStart().startsWith("{") && input.size > 1048576) throw "The SOG metadata is too large";
  if (start.startsWith("PK\x03\x04") || !binaryData && start.trimStart().startsWith("{")) return vertices(input, false, await codecs().sog(file, await input.slice()));
  if (start.startsWith("NGSP") || head[0] === 31 && head[1] === 139) return vertices(input, false, codecs().spz(await input.slice()));
  if (head.length >= 5120 && head[0] === 0 && head[1] === 1 && head.readUInt32LE(4) > 0 && head.readUInt32LE(4) <= (input.size - 4096) / 1024) return vertices(input, false, codecs().ksplat(await input.slice()));
  if (start.startsWith("ASTM-E57") || start.startsWith("LASF") && head[104] & 0xc0) return settle(await codecs().survey(file, binary, head));
  if (start.startsWith("LASF")) return settle(readLas(await input.slice()));
  if (/^(?:FIELDS|COLUMNS)\s+/im.test(start) && /^DATA\s+/im.test(start)) return settle(readPcd(await input.slice()));
  if (!binaryData) {
    if (!/[0-9]/.test(start)) throw none;
    const ptx = /^\s*\d+[ \t]*\r?\n\s*\d+[ \t]*\r?\n/.test(start);
    return settle((ptx ? readPtx : readText)(await input.slice()));
  }
  if (!/\.splat$/i.test(file)) {
    const rotation = head.subarray(28, 32).reduce((square, value) => square + (value - 128) ** 2, 0);
    if (input.size % 32 || Math.abs(Math.sqrt(rotation) - 128) > 2) throw "This is not a file of points";
  }
  return vertices(input, false);
}
