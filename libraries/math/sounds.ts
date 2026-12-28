import { any, number, sound, union, typeOf, type Kind, type Sound } from "@gemma/core";
import { kindsOf, mediaIn, period, soundKey, soundSpan } from "@gemma/core/internal.ts";
import { combine, format, overflow, type Channels, type Part } from "@gemma/core/blocks.ts";

export type Either = number | Sound;
export const either = union(number(), sound()), isSound = (value: unknown): value is Sound => typeof value === "object" && mediaIn(value, false) === "sound";

export function kindOf(names: readonly string[], others: readonly string[] = []) {
  if (![...names, ...others].some(name => typeOf(name))) return either;
  const kinds = names.map(name => kindsOf(typeOf(name))).filter(kinds => kinds.length), may = (name: string) => kinds.flat().some(({ type }) => type === name);
  return kinds.some(kinds => kinds.every(({ type }) => type === "sound")) ? sound() : may("any") ? any() as Kind<Either> : may("sound") ? either : number();
}

export function mix(previous: Channels | undefined, parts: readonly (readonly [name: string, value: Either, level: number, input?: string])[], product = false) {
  const channels: Channels = {}, sounds: Part[] = [];
  for (const [name, value, level, input = name.toLowerCase()] of parts) {
    if (isSound(value)) sounds.push([soundKey(input), value, level]);
    else if (value !== 0) throw `${name} must be a sound`;
  }
  const layout = format(sounds, previous, soundSpan);
  const result = combine(sounds, channels, previous, period(), layout, product);
  return { result, channels, error: overflow(channels) };
}
