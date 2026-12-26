import { withGaps, type Table } from "@gemma/core";

export const media = (shape: unknown): boolean => shape === "sound" || shape !== null && typeof shape === "object" && !Object.hasOwn(shape, "literal") &&
  (["texture", "mesh"].some(kind => Object.hasOwn(shape, kind)) || Object.values(shape).some(media));

const turn = (a: number, b: number) => (b - a + 540) % 360 - 180;
function turned(a: unknown, b: unknown, part: number): unknown {
  if (typeof a === "number" && typeof b === "number") return between(a, a + turn(a, b), part);
  if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return between(a, b, part);
  const steps = a.map((angle, i) => turn(angle, b[i]));
  return steps.some(step => Math.abs(step) > 90) ? part < 0.5 ? a : b : withGaps(a.map((angle, i) => angle + steps[i] * part));
}

export function between(a: unknown, b: unknown, part: number): unknown {
  if (typeof a === "number" && typeof b === "number") {
    const mixed = a + (b - a) * part;
    return Number.isFinite(mixed) ? mixed : a;
  }
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a;
  if (Array.isArray(a)) {
    if (!Array.isArray(b)) return a;
    if (a.some(row => row?.id !== undefined)) {
      const later = new Map(b.map(row => [row?.id, row]));
      return withGaps(a.map(row => row && later.has(row.id) ? between(row, later.get(row.id), part) : row));
    }
    return a.length === b.length ? withGaps(a.map((item, i) => between(item, b[i], part))) : a;
  }
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, (key === "rotation" ? turned : between)(item, (b as Table<unknown>)[key] ?? null, part)]));
}

export function filled(old: unknown, value: unknown, ticks: number, most: number) {
  const missed = Math.max(0, Math.min(ticks - 1, most));
  return Array.from({ length: missed }, (_, i) => between(old, value, 1 - (missed - i) / ticks));
}
