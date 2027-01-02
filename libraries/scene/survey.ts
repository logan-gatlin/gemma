import { damaged, viewOf, wholeOf } from "./ply.ts";
import { attributes, kept, most, none, risen, roomFor, type Found } from "./scan.ts";

export async function convert(binary: string | undefined, args: string[], input?: Uint8Array) {
  if (!binary) throw "This kind of scan needs the Gemma app";
  const child = Bun.spawn([binary, "scan-file", ...args], { stdin: input ?? "ignore", stdout: "pipe", stderr: "pipe", windowsHide: true, timeout: 180_000, killSignal: "SIGKILL" });
  const [out, error, status] = await Promise.all([child.stdout.bytes(), child.stderr.text(), child.exited]);
  if (child.signalCode) throw "Reading this scan stopped because its data is damaged or too large";
  if (status) throw error.trim().slice(0, 300) || damaged;
  return out;
}

export async function survey(file: string, binary: string | undefined, head: Buffer): Promise<Found> {
  const laz = head.toString("ascii", 0, 4) === "LASF";
  const bytes = await convert(binary, ["open", file, String(most)]);
  const view = viewOf(bytes), total = Number(view.getBigUint64(0, true)), count = kept(total), flags = bytes[8];
  const extra = attributes.filter((_, i) => flags & (2 << i)), base = flags & 1 ? 30 : 24, stride = base + 8 * extra.length;
  const from = 13 + view.getUint32(9, true);
  if (!count) throw none;
  if (bytes.length !== from + count * stride) throw damaged;
  roomFor(bytes.length + count * (112 + extra.length * 16));
  const column = (k: number) => {
    const data = new Float64Array(count);
    for (let i = 0; i < count; i++) {
      const at = from + stride * i;
      data[i] = k >= 6 ? view.getFloat64(at + base + (k - 6) * 8, true) : k < 3 ? view.getFloat64(at + k * 8, true) : view.getUint16(at + 24 + (k - 3) * 2, true);
    }
    return data;
  };
  const paint = flags & 1 ? [3, 4, 5].map(column) : null;
  const fields = Object.fromEntries(extra.map((name, i) => [name, column(i + 6)]));
  return { total, attributes: fields, crs: Buffer.from(bytes.subarray(13, from)).toString("hex"), adjusted: !!(flags & 64), place: [0, 1, 2].map(column), paint, whole: paint && laz && head.toString("ascii", 58, 63) !== "Gemma" ? Math.max(255, wholeOf(paint)) : 65535, up: risen };
}
