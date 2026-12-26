import { any, createSound, members, number, sound, union, type Kind, type Sound, type Table } from "@gemma/core";

export type Either = number | Sound;
export const either = union(number(), sound()), isSound = (value: unknown): value is Sound => typeof value === "object" && value !== null && "sound" in value;

export function kindOf({ shapes, connected }: { readonly shapes: Table<Kind>; readonly connected: readonly string[] }, keys: readonly string[]) {
  const kinds = keys.filter(key => connected.includes(key)).map(key => members(shapes[key])), may = (kind: Kind) => kinds.flat().includes(kind);
  if (!connected.length) return either;
  return kinds.some(kind => kind.every(shape => shape === sound())) ? sound() : may(any()) ? any() as Kind<Either> : may(sound()) ? either : number();
}

export function mix(...parts: readonly (readonly [name: string, value: Either, level: number])[]) {
  const odd = parts.find(([, value]) => !isSound(value) && value !== 0), sounds = parts.flatMap(([, value, level]) => isSound(value) ? [{ value, level }] : []);
  if (odd) throw `${odd[0]} must be a sound`;
  return createSound("mix", { from: sounds.map(({ value }) => value), levels: sounds.map(({ level }) => level) });
}
