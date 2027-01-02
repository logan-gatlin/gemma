import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { readCloud } from "../libraries/scene/scan-codecs.ts";
import write from "../libraries/scene/write-cloud.ts";

const binary = resolve("target/debug", process.platform === "win32" ? "gemma.exe" : "gemma");
const sample = {
  binary, position: Float64Array.of(-500, 0, 0, NaN, NaN, NaN, 500, 200, -100, 0, 150, -100),
  color: Float64Array.of(1, 0, 0, 1, NaN, NaN, NaN, NaN, 0, 1, 0, 1, 0, 0, 1, 1),
  survey: { scale: 100, center: [100, 2, -50] as const },
};
const shape = {
  splat: Float64Array.of(4, 8, 5, NaN, NaN, NaN, 4, 4, 1, 2, 4, 1),
  rotation: Float64Array.of(30, 20, 90, NaN, NaN, NaN, 180, 45, -20, -90, 30, 20),
  opacity: Float64Array.of(0.5, NaN, 0.75, 0.25),
};

for (const name of ["ply", "xyz", "pts", "las", "laz", "pcd", "e57", "csv", "txt", "splat", "ksplat", "spz", "sog", "Gaussian ply"]) {
  test(name + " preserves the remaining points in survey units even with a different file ending", async () => {
    const dir = await mkdtemp(resolve("target/scan-test-")), path = join(dir, "points.unknown");
    try {
      const splats = ["splat", "ksplat", "spz", "sog", "Gaussian ply"].includes(name), kind = name.split(" ").at(-1)!;
      const { bytes, warning } = await write(kind, splats ? { ...sample, ...shape } : sample, path);
      expect(warning).toBeUndefined();
      await Bun.write(path, bytes);
      const result = await readCloud(path, binary);
      expect(result.count).toBe(3);
      [95, 2, -50, 105, 4, -51, 100, 3.5, -51].forEach((value, k) => {
        const actual = result.position[k] / result.survey.scale + result.survey.center[k % 3];
        expect(actual).toBeCloseTo(value, 3);
        expect(result.color![4 * Math.floor(k / 3) + k % 3]).toBeCloseTo(Number(k % 4 === 0), 2);
      });
      if (splats) {
        expect(result.opacity![0]).toBeCloseTo(0.5, 2);
        expect(result.splat![0] / result.survey.scale).toBeCloseTo(0.04, 2);
        [30, 20, 90].forEach((angle, k) => expect(result.rotation![k]).toBeCloseTo(angle, 0));
      }
    } finally {
      await rm(dir, { recursive: true });
    }
  });
}

test("Point tint mixes with white while opacity controls transparency", async () => {
  const position = Float64Array.of(1, 2, 3), opacity = Float64Array.of(0.75);
  const color = Float64Array.of(1, 0, 0, 0.5);
  const { bytes } = await write("csv", { position, opacity, color }, "");
  expect(bytes.toString()).toBe("x,y,z,red,green,blue,opacity\n1,-3,2,1,0.5,0.5,0.75\n");
  const result = await write("xyz", { position, opacity, color }, "");
  expect(result.warning).toContain("transparency");
});

test("A raw SPLAT can start with a JSON brace", async () => {
  const dir = await mkdtemp(resolve("target/scan-test-")), path = join(dir, "points.splat");
  try {
    const position = Float64Array.of(0.17, 0, 0), splat = Float64Array.of(1, 1, 1);
    const { bytes } = await write("splat", { position, splat }, path);
    await Bun.write(path, bytes);
    expect((await readCloud(path, binary)).survey.center[0]).toBeCloseTo(0.17);
    for (const kind of ["splat", "ksplat"]) await expect(Promise.resolve(write(kind, { position, splat, scale: Float64Array.of(0) }, path))).rejects.toContain("no size");
  } finally {
    await rm(dir, { recursive: true });
  }
});

test("Survey attributes follow the surviving rows", async () => {
  const dir = await mkdtemp(resolve("target/scan-test-"));
  try {
    const intensity = Float64Array.of(22, NaN, 33, 44), classification = Float64Array.of(2, NaN, 5, 6);
    const returns = Float64Array.of(1, NaN, 2, 3), gpsTime = Float64Array.of(100.25, NaN, 101.5, 102.75);
    const input = { ...sample, intensity, classification, returnNumber: returns, numberOfReturns: returns, gpsTime };
    for (const kind of ["las", "laz", "e57", "pcd", "ply", "csv"]) {
      const path = join(dir, "scan." + kind);
      await Bun.write(path, (await write(kind, input, path)).bytes);
      const cloud = await readCloud(path, binary);
      for (const name of ["intensity", "classification", "returnNumber", "numberOfReturns", "gpsTime"] as const)
        expect(Array.from(cloud[name]!)).toEqual(Array.from(input[name]).filter(Number.isFinite));
    }
  } finally {
    await rm(dir, { recursive: true });
  }
});

test("Mixed surveys save the scene coordinates with a warning", async () => {
  const survey = { mixed: true, scale: 1, center: [0, 0, 0] as const };
  const position = Float64Array.of(-500, 0, 0, 500, 0, 0), intensity = Float64Array.of(22, NaN);
  const { bytes, warning } = await write("csv", { survey, position, intensity }, "");
  expect(bytes.toString()).toBe("x,y,z,intensity\n-500,0,0,22\n500,0,0,0\n");
  expect(warning).toContain("scene units");
  expect(warning).toContain("Missing survey fields");
});
