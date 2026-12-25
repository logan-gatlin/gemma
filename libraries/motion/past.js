import { withGaps } from "@gemma/core";

export const media = shape => shape === "sound" || shape !== null && typeof shape === "object" && !Object.hasOwn(shape, "literal") &&
  (["texture", "mesh"].some(kind => Object.hasOwn(shape, kind)) || Object.values(shape).some(media));

export function between(a, b, part) {
  if (typeof a === "number" && typeof b === "number") {
    const mixed = a + (b - a) * part;
    return Number.isFinite(mixed) ? mixed : a;
  }
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a;
  if (Array.isArray(a)) return a.length === b.length ? withGaps(a.map((item, i) => between(item, b[i], part))) : a;
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, between(item, b[key] ?? null, part)]));
}

export function filled(old, value, ticks, most) {
  const missed = Math.max(0, Math.min(ticks - 1, most));
  return Array.from({ length: missed }, (_, i) => between(old, value, 1 - (missed - i) / ticks));
}
