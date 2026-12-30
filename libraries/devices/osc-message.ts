import { words as written } from "@gemma/ui";

type Argument = string | number | boolean;
export const words = (value: unknown): string => Array.isArray(value) ? value.map(words).join("  ")
  : typeof value === "number" ? written(value) : String(value);

function text(value: string) {
  const bytes = Buffer.from(value.replaceAll("\0", ""));
  return Buffer.concat([bytes, Buffer.alloc(4 - bytes.length % 4)]);
}

function argument(value: Argument): readonly [string, Buffer] {
  if (typeof value === "string") return ["s", text(value)];
  const bytes = Buffer.alloc(4);
  if (typeof value === "boolean") bytes.writeInt32BE(Number(value));
  else bytes.writeFloatBE(value);
  return [typeof value === "boolean" ? "i" : "f", bytes];
}

export function message(address: string, value: readonly (Argument | readonly (Argument | null)[] | null)[]) {
  const parts = value.flat().filter(part => part !== null).map(argument);
  return parts.length ? Buffer.concat([text(address), text("," + parts.map(([tag]) => tag).join("")), ...parts.map(([, bytes]) => bytes)]) : null;
}

export function unpack(packet: Uint8Array, address: string, tell: (parts: Argument[], pulse: boolean, start: number) => void, depth = 0) {
  const bytes = Buffer.from(packet.buffer, packet.byteOffset, packet.byteLength);
  let at = 0;
  function take(size: number) {
    const from = at;
    at += Math.ceil(size / 4) * 4;
    if (size < 0 || at > bytes.length) throw new RangeError();
    return from;
  }
  function string() {
    const end = bytes.indexOf(0, at);
    if (end < 0) throw new RangeError();
    return bytes.toString("utf8", take(end - at + 1), end);
  }
  const parts: Argument[] = [];
  let tapped = false;
  try {
    const name = string();
    if (name === "#bundle") {
      take(8);
      while (depth < 8 && at < bytes.length) {
        const size = bytes.readUInt32BE(take(4)), begin = take(size);
        unpack(bytes.subarray(begin, begin + size), address, tell, depth + 1);
      }
      return;
    }
    if (name !== address) return;
    const tags = at < bytes.length ? string() : ",";
    if (!tags.startsWith(",")) return;
    tapped = tags === ",";
    for (const tag of tags.slice(1)) {
      if (tag === "i") parts.push(bytes.readInt32BE(take(4)));
      else if (tag === "f") parts.push(bytes.readFloatBE(take(4)));
      else if (tag === "h") parts.push(Number(bytes.readBigInt64BE(take(8))));
      else if (tag === "d") parts.push(bytes.readDoubleBE(take(8)));
      else if (tag === "s" || tag === "S") parts.push(string());
      else if (tag === "T" || tag === "F") parts.push(tag === "T");
      else if (tag === "b") take(bytes.readUInt32BE(take(4)));
      else if ("cmr".includes(tag)) take(4);
      else if (tag === "t") take(8);
    }
  } catch { return; }
  const values = parts.filter(value => typeof value !== "number" || Number.isFinite(value));
  if (tapped) tell([true], true, packet.byteOffset);
  else if (values.length) tell(values, false, packet.byteOffset);
}
