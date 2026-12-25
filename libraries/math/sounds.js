import { any, createSound, members, number, sound, union } from "@gemma/core";

export const either = union(number(), sound()), isSound = value => typeof value === "object" && value?.sound !== undefined;

export function kindOf({ shapes, connected }, keys) {
  const kinds = keys.filter(key => connected.includes(key)).map(key => members(shapes[key])), may = kind => kinds.flat().includes(kind);
  if (!connected.length) return either;
  return kinds.some(kind => kind.every(shape => shape === sound())) ? sound() : may(any()) ? any() : may(sound()) ? either : number();
}

export function mix(...parts) {
  const odd = parts.find(([, value]) => !isSound(value) && value !== 0), sounds = parts.filter(([, value]) => isSound(value));
  if (odd) throw `${odd[0]} must be a sound`;
  return createSound("mix", { from: sounds.map(([, value]) => value), levels: sounds.map(([, , level]) => level) });
}
