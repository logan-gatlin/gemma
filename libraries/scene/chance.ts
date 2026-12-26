const { floor, imul } = Math;

export function luck(id: number, k: number, seed: number) {
  let n = imul(id + 1, 0x9e3779b1) ^ imul(floor(id / 2 ** 32) + k + 11, 0x85ebca6b) ^ imul(floor(seed) + 3, 0xc2b2ae35);
  n = imul(n ^ n >>> 15, 0x2c1b3c6d);
  n = imul(n ^ n >>> 12, 0x297a2d39);
  return ((n ^ n >>> 15) >>> 0) / 2 ** 32;
}
