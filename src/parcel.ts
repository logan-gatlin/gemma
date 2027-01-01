type Walked = readonly ["u"] | readonly ["n" | "f", string] | readonly ["d", number | null] | readonly ["a" | "s", readonly unknown[]] | readonly ["m", readonly (readonly [unknown, unknown])[]] | readonly ["o", readonly (readonly [key: string, item: unknown])[]] | readonly ["t", type: number, at: number, length: number];

export const largest = 144 << 20;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const TYPES: readonly { new (data: ArrayBufferLike): ArrayBufferView; readonly BYTES_PER_ELEMENT: number }[] = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array, BigInt64Array, BigUint64Array, ...globalThis.Float16Array ? [Float16Array] : []];
export function serialize(value: unknown) {
  const bulk: (readonly [at: number, bytes: Uint8Array])[] = [];
  let size = 0;
  const walk = (value: unknown): unknown => {
    if (value === undefined) return ["u"];
    if (typeof value === "bigint") return ["n", String(value)];
    if (typeof value === "number" && (!Number.isFinite(value) || Object.is(value, -0))) return ["f", Object.is(value, -0) ? "-0" : String(value)];
    if (typeof value === "function" || typeof value === "symbol") throw new Error("Functions and symbols can't cross a cable.");
    if (value === null || typeof value !== "object") return value;
    if (Array.isArray(value)) return ["a", Array.from(value, walk)];
    if (value instanceof Date) return ["d", value.getTime()];
    if (value instanceof Map) return ["m", Array.from(value, ([key, item]) => [walk(key), walk(item)])];
    if (value instanceof Set) return ["s", Array.from(value, walk)];
    if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) {
      const raw = value instanceof ArrayBuffer;
      const type = raw ? -1 : value instanceof DataView ? -2 : TYPES.indexOf(value instanceof Uint8Array ? Uint8Array : value.constructor as typeof Uint8Array);
      if (type === -1 && !raw) throw new Error("This buffer can't cross a cable.");
      const at = size, bytes = raw ? new Uint8Array(value) : new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
      bulk.push([at, bytes]);
      size = Math.ceil((size + bytes.length) / 8) * 8;
      return ["t", type, at, bytes.length];
    }
    return ["o", Object.entries(value).map(([key, item]) => [key, walk(item)])];
  };
  const head = encoder.encode(JSON.stringify(walk(value))), start = Math.ceil((8 + head.length) / 8) * 8, bytes = new Uint8Array(start + size);
  new DataView(bytes.buffer).setUint32(0, head.length, true);
  bytes.set(head, 8);
  for (const [at, part] of bulk) bytes.set(part, start + at);
  return bytes;
}

export function deserialize(bytes: Uint8Array) {
  const size = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(0, true), start = Math.ceil((8 + size) / 8) * 8;
  if (start > bytes.length) throw new Error("Missing cable data.");
  const walk = (item: unknown): unknown => {
    if (!Array.isArray(item)) return item;
    const [kind, value, at, length] = item as readonly unknown[] as Walked;
    switch (kind) {
      case "u": return undefined;
      case "n": return BigInt(value);
      case "f": return Number(value);
      case "a": return value.map(walk);
      case "d": return new Date(value ?? NaN);
      case "m": return new Map(value.map(([key, item]) => [walk(key), walk(item)]));
      case "s": return new Set(value.map(walk));
      case "o": return Object.fromEntries(value.map(([key, item]) => [key, walk(item)]));
      case "t": {
        if (!Number.isSafeInteger(at) || !Number.isSafeInteger(length) || at < 0 || length < 0 || start + at + length > bytes.byteLength) throw new Error("Missing cable data.");
        const from = bytes.byteOffset + start + at, copy = bytes.buffer.slice(from, from + length);
        return value === -1 ? copy : value === -2 ? new DataView(copy) : new TYPES[value](copy);
      }
    }
  };
  return walk(JSON.parse(decoder.decode(bytes.subarray(8, 8 + size))));
}
