import type { Numbers } from "@gemma/core";

export const layers = 8, gain = 2.5;
const primes = [0x8da6b343, 0xd8163841, 0xcb1ab31f, 0x9e3779b1].map(n => n | 0);
const turn = [0.211324865405187, 0.577350269189626], shift = [0.31, 0.17, 0.73];

function mix(n: number) {
  n = Math.imul(n ^ n >>> 15, 0x2c1b3c6d);
  n = Math.imul(n ^ n >>> 12, 0x297a2d39);
  return n ^ n >>> 15;
}

function slope(key: number, x: number, y: number, z: number) {
  const edge = key & 15, a = edge < 8 ? x : y, b = edge < 4 ? y : edge === 12 || edge === 14 ? x : z;
  return (edge & 1 ? -a : a) + (edge & 2 ? -b : b);
}

const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
const blend = (a: number, b: number, t: number) => a + (b - a) * t;

function layer(x: number, y: number, z: number, key: number) {
  const left = Math.floor(x), low = Math.floor(y), near = Math.floor(z);
  const a = x - left, b = y - low, c = z - near, u = fade(a), v = fade(b), w = fade(c);
  const i = Math.imul(left, primes[0]), j = Math.imul(low, primes[1]), k = Math.imul(near, primes[2]) ^ key;
  const i1 = i + primes[0] | 0, j1 = j + primes[1] | 0, k1 = Math.imul(near + 1, primes[2]) ^ key;
  return blend(
    blend(
      blend(slope(mix(i ^ j ^ k), a, b, c), slope(mix(i1 ^ j ^ k), a - 1, b, c), u),
      blend(slope(mix(i ^ j1 ^ k), a, b - 1, c), slope(mix(i1 ^ j1 ^ k), a - 1, b - 1, c), u), v),
    blend(
      blend(slope(mix(i ^ j ^ k1), a, b, c - 1), slope(mix(i1 ^ j ^ k1), a - 1, b, c - 1), u),
      blend(slope(mix(i ^ j1 ^ k1), a, b - 1, c - 1), slope(mix(i1 ^ j1 ^ k1), a - 1, b - 1, c - 1), u), v), w);
}

export function perlin([x, y = 0, z = 0]: Numbers, detail: number, seed: number) {
  const flat = -turn[0] * (x + y) + turn[1] * z, start = Math.imul(seed, primes[3]);
  const place = [x + flat, y + flat, turn[1] * (z - x - y)];
  let sum = 0, power = 0, size = 1;
  for (let i = 0, scale = 1; i < layers && size > 0; i++, scale *= 2, size *= detail) {
    sum += size * layer(place[0] * scale + shift[0] * (i + 1), place[1] * scale + shift[1] * (i + 1),
      place[2] * scale + shift[2] * (i + 1), mix(start + i | 0));
    power += size * size;
  }
  const level = gain * sum / Math.sqrt(power) || 0;
  return 0.5 + 0.5 * level / Math.sqrt(1 + level * level);
}
