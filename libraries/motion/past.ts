import type { Kind, Table } from "@gemma/core";

export function media(shape?: Kind | null): boolean {
  if (!shape) return false;
  return ["texture", "mesh", "sound"].includes(shape.type) || media(shape.optional) || media(shape.items) ||
    !!shape.union?.some(media) || Object.values(shape.fields ?? {}).some(media);
}

export const discrete = (value: unknown) => value instanceof Map || value instanceof Set || value instanceof Date || ArrayBuffer.isView(value);

const turn = (a: number, b: number) => (b - a + 540) % 360 - 180;
function turned(a: unknown, b: unknown, part: number): unknown {
  if (typeof a === "number" && typeof b === "number") return between(a, a + turn(a, b), part);
  if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length || [...a, ...b].some(n => typeof n !== "number")) return between(a, b, part);
  const steps = a.map((angle, i) => turn(angle, b[i]));
  return steps.some(step => Math.abs(step) > 90) ? part < 0.5 ? a : b : a.map((angle, i) => angle + steps[i] * part);
}

export function between(a: unknown, b: unknown, part: number): unknown {
  if (typeof a === "number" && typeof b === "number") {
    const mixed = a + (b - a) * part;
    return Number.isFinite(mixed) ? mixed : a;
  }
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object" || discrete(a) || discrete(b)) return a;
  if (Array.isArray(a)) {
    if (!Array.isArray(b)) return a;
    if (a.some(row => row?.id !== undefined)) {
      const later = new Map(b.map(row => [row?.id, row]));
      return a.map(row => row && later.has(row.id) ? between(row, later.get(row.id), part) : row);
    }
    return a.length === b.length ? a.map((item, i) => between(item, b[i], part)) : a;
  }
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, (key === "rotation" ? turned : between)(item, (b as Table<unknown>)[key] ?? null, part)]));
}
