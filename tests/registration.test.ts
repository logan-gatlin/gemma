import { expect, test } from "bun:test";
import { project, pyramid, register } from "../libraries/graphics/registration.ts";

test("A brighter exposure with a moving foreground lines up across the frame", () => {
  const width = 512, height = 352, { sin, cos } = Math;
  const scene = (x: number, y: number) => 0.5 + 0.1 * (sin(0.22 * x + 5 * sin(y * 0.04)) + cos(y * 0.13 + 12 * sin(x * 0.02)) + sin(x * 0.42 + y * 0.21));
  const frame = (sample: typeof scene) => pyramid({ width, height, data: Float32Array.from({ length: width * height }, (_, i) => sample(i % width + 0.5, Math.floor(i / width) + 0.5)) });
  const reference = frame(scene), lens = [1.03, 0.05, -14, -0.05, 1.03, 8, 0.00012, -0.00006];
  const shot = frame((x, y) => x < 135 && y > 140 ? sin(x + y) : 1.8 * scene(...project(lens, x, y)));
  const h = register(reference, shot)!;
  for (const x of [25, 250, 475]) for (const y of [30, 175, 320]) {
    const [u, v] = project(h, ...project(lens, x, y));
    expect(Math.hypot(x - u, y - v)).toBeLessThan(0.6);
  }
  expect(register(reference, frame(() => 0.5))).toBeNull();
});

test("A small shift follows the nearest repeat of a chart", () => {
  const width = 1000, height = 666, { sin, cos } = Math;
  const frame = (shift: number) => pyramid({ width, height, data: Float32Array.from({ length: width * height }, (_, i) => {
    const x = i % width + 0.5 - shift / 6, y = Math.floor(i / width) + 0.5;
    return 0.5 + 0.1 * (sin(0.22 * x + 5 * sin(y * 0.04)) + cos(y * 0.13 + 12 * sin(x * 0.02)) + sin(x * 0.42 + y * 0.21));
  }) });
  const h = register(frame(0), frame(7), 6)!;
  for (const x of [10, 3000, 5990]) {
    const [u, v] = project(h, x, 2000);
    expect(Math.hypot(u - x - 7, v - 2000)).toBeLessThan(0.05);
  }
});
