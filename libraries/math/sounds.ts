import { any, createSound, number, sound, union, typeOf, type Kind, type Sound } from "@gemma/core";
import { kindsOf } from "@gemma/core/internal.ts";

export type Either = number | Sound;
export const either = union(number(), sound()), isSound = (value: unknown): value is Sound => typeof value === "object" && value !== null && "sound" in value;

export function kindOf(names: readonly string[], others: readonly string[] = []) {
  if (![...names, ...others].some(name => typeOf(name))) return either;
  const kinds = names.map(name => kindsOf(typeOf(name))).filter(kinds => kinds.length), may = (name: string) => kinds.flat().some(({ type }) => type === name);
  return kinds.some(kinds => kinds.every(({ type }) => type === "sound")) ? sound() : may("any") ? any() as Kind<Either> : may("sound") ? either : number();
}

export function mix(...parts: readonly (readonly [name: string, value: Either, level: number])[]) {
  const odd = parts.find(([, value]) => !isSound(value) && value !== 0), sounds = parts.flatMap(([, value, level]) => isSound(value) ? [{ value, level }] : []);
  if (odd) throw `${odd[0]} must be a sound`;
  return createSound("mix", { from: sounds.map(({ value }) => value), levels: sounds.map(({ level }) => level) });
}
