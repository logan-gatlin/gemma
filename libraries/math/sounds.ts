import { warn, type Sound } from "@gemma/core";
import { mediaIn, period, soundKey, soundSpan } from "@gemma/core/internal.ts";
import { combine, format, overflow, type Channels, type Part } from "@gemma/core/blocks.ts";

export type Either = number | Sound;
export const isSound = (value: unknown): value is Sound => typeof value === "object" && mediaIn(value, false) === "sound";

export function mix(previous: Channels | undefined, parts: readonly (readonly [name: string, value: Either, level: number, input?: string])[], product = false) {
  const channels: Channels = {}, sounds: Part[] = [];
  for (const [name, value, level, input = name.toLowerCase()] of parts) {
    if (isSound(value)) sounds.push([soundKey(input), value, level]);
    else if (value !== 0) throw `${name} must be a sound`;
  }
  const layout = format(sounds, previous, soundSpan);
  const result = combine(sounds, channels, previous, period(), layout, product);
  const error = overflow(channels);
  if (error) warn(error);
  return { result, channels };
}
