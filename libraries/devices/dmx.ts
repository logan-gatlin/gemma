import { clamp, withFallback } from "@gemma/core/internal.ts";
import { field } from "@gemma/ui";

export const lines = { "Art-Net": { first: 0, last: 32767, port: 6454 }, sACN: { first: 1, last: 63999, port: 5568 } } as const;
export type Protocol = keyof typeof lines;

export function universe(protocol: Protocol, value: number | undefined) {
  const { first, last } = lines[protocol];
  return Math.floor(clamp(value ?? first, first, last));
}

export function universeField(protocol: Protocol) {
  const { first, last } = lines[protocol];
  return field("universe", withFallback(first, { min: first, max: last, step: 1 }));
}
