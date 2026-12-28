import { expect, test } from "bun:test";
import type { Vector3 } from "@gemma/core";
import { fitProjector } from "../libraries/scene/calibration.ts";
import { cameras, project, viewOf } from "../libraries/scene/view.ts";

test("Six and ten landmarks recover a shifted projector and reject flat or conflicting matches", () => {
  const truth = cameras.from({ position: [410, 320, 730], target: [30, -20, 10], up: [0.12, 1, 0.07], angle: 41, shift: [0.11, -0.18] });
  const view = viewOf(truth);
  const points: Vector3[] = [
    [-130, 95, 90], [130, 95, 90], [130, -95, 90], [-130, -95, 90], [130, -95, -90], [-130, 95, -90],
    [130, 95, -90], [32, 18, 140], [-76, -55, 166], [72, -40, -120],
  ];
  const match = (point: Vector3) => ({ point, pixel: project(view, point).position });
  const pairs = points.map(match);
  for (const count of [6, 10]) for (const noise of [0, 0.35]) {
    const given = pairs.slice(0, count).map(({ point, pixel: [x, y] }, i) => ({
      point, pixel: [x + noise * Math.sin(3 * i), y + noise * Math.cos(5 * i)] as const,
    }));
    const fit = fitProjector(given, truth.frame);
    expect(fit.fault).toBeNull();
    const camera = fit.camera!, found = viewOf(camera);
    expect(Math.hypot(...camera.position.map((n, i) => n - truth.position[i]))).toBeLessThan(noise ? 20 : 1e-6);
    expect(Math.abs(camera.angle - truth.angle)).toBeLessThan(noise ? 1 : 1e-6);
    truth.shift.forEach((n, i) => expect(Math.abs(n - camera.shift[i])).toBeLessThan(noise ? 0.02 : 1e-6));
    for (const { point, pixel } of pairs) {
      const [x, y] = project(found, point).position;
      expect(Math.hypot(x - pixel[0], y - pixel[1])).toBeLessThan(noise ? 2 : 1e-6);
    }
  }
  for (const depth of [0, 1e-5]) {
    const flat = points.map(([x, y, z], i) => match([x + 7 * i, y, 0.5 * x + 3.5 * i - 0.3 * y + depth * z]));
    expect(fitProjector(flat, truth.frame).fault).toContain("plane");
  }
  const fiveOnOneFace = [...pairs.slice(0, 4), match([12, 30, 90]), pairs[4]];
  expect(fitProjector(fiveOnOneFace, truth.frame).camera?.angle).toBeCloseTo(truth.angle, 6);
  expect(fitProjector(pairs.slice(0, 4), truth.frame).fault).toContain("2 more");
  expect(fitProjector(pairs.with(1, pairs[0]), truth.frame).camera).toBeNull();
  expect(fitProjector(pairs.with(1, { ...pairs[1], pixel: pairs[0].pixel }), truth.frame).camera).toBeNull();
  expect(fitProjector(pairs.toReversed().map(({ point }, i) => ({ point, pixel: pairs[i].pixel })), truth.frame).camera).toBeNull();
  const wrong = pairs.with(6, { ...pairs[6], pixel: [pairs[6].pixel[0], pairs[6].pixel[1] + 100] });
  for (const count of [7, 10]) {
    const fit = fitProjector(wrong.slice(0, count), truth.frame);
    expect(fit.excluded).toBe(6);
    expect(fit.camera?.angle).toBeCloseTo(truth.angle, 6);
  }
  const frame = [1440, 1080] as const;
  const cube = Array.from({ length: 8 }, (_, i): Vector3 => [i & 1 ? 1 : -1, i & 2 ? 1 : -1, i & 4 ? 1 : -1]);
  const given = (points: Vector3[], distance: number, angle = 40, shift = 0, noise = 0) => {
    const focal = 540 / Math.tan(angle * Math.PI / 360);
    return points.map(([x, y, z], i) => {
      const a = x + shift * 1440 * distance / focal, scale = focal / (distance - z);
      return { point: [a, y, z] as const, pixel: [720 + a * scale - 1440 * shift + noise * Math.sin(3 * i), 540 - y * scale + noise * Math.cos(5 * i)] as const };
    });
  };
  const mirrored = given(cube, 40).map(({ point, pixel: [x, y] }) => ({ point, pixel: [1440 - x, y] as const }));
  expect(fitProjector(mirrored, frame).fault).toContain("mirror");
  expect(fitProjector(given([...cube, [0.1, 0.1, 25]], 24), frame).fault).toContain("behind");
  const thin: Vector3[] = [[-1, 1, 0], [1, 1, 0], [1, -1, 0], [-1, -1, 0], [0.3, 0.6, 0.004], [-0.6, -0.7, 0.004]];
  expect(fitProjector(given(thin, 24, 40, 0, 0.35), frame).camera).toBeNull();
  expect(fitProjector(given(cube, 100, 40, 0, 0.35), frame).camera).toBeNull();
  expect(fitProjector(given(cube, 24, 179), frame).camera?.angle).toBeCloseTo(179, 6);
  expect(fitProjector(given(cube, 24, 40, 2.05), frame).camera?.shift[0]).toBeCloseTo(2.05, 6);
});
