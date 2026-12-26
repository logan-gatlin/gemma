import { instruments, type Tools } from "@gemma/core";

export const width = 212, middle = width / 2, tall = 62, row = 25;

export interface Seat { readonly i: number; readonly x: number; readonly far: number }

export function along(count: number, pitch: number, place: number | null) {
  const roll = instruments.travel("roll", place ?? 0), reach = 0.5 * width / pitch + 0.6, seats: Seat[] = [];
  for (let i = Math.max(0, Math.ceil(roll - reach)); i <= Math.min(count - 1, roll + reach); i++) seats.push({ i, x: middle + (i - roll) * pitch, far: Math.abs(i - roll) });
  return seats;
}

export const bed = (p: Tools, top: number) => p.opening(0, top, width, tall, { fill: "#222c30" });

interface Cover { readonly count: number; readonly pitch: number; readonly place: number | null; readonly color: string; readonly taken?: ReadonlySet<number | null>; readonly preview: boolean }
export function cover(p: Tools, top: number, seats: readonly Seat[], { count, pitch, place, color, taken = new Set([place]), preview }: Cover) {
  const y = top + row, side = pitch / 2, long = 2 * side - 14;
  if (preview) p.veil({ y: top, height: tall });
  p.lip(0, top, width, tall, { ends: 16 });
  for (const { i, x } of seats) {
    if (x > 12 && x < width - 12) p.text(String(i), x, top + 54, taken.has(i) ? color : instruments.low, 10);
    if (taken.has(i) && i !== place) p.line(x - side + 6, top + 43, x + side - 6, top + 43, color, 2);
  }
  if (!count) p.note("—", { y });
  else if (place !== null) p.path(`M${middle - side} ${y - 9}v-6.5h7m${long} 0h7v6.5M${middle - side} ${y + 9}v6.5h7m${long} 0h7v-6.5`, color, 2);
}
