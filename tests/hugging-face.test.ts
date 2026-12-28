import { expect, test } from "bun:test";
import { predict } from "../libraries/graphics/hub-model.ts";
import { sources, type Revision } from "../libraries/graphics/hub.ts";
import { decodeImage } from "../libraries/graphics/image-file.ts";
import { missing } from "../libraries/graphics/onnx-runtime.ts";

const variants = ["Name a Picture", "Find Objects", "Match Words", "Depth Anything", "Portrait Mask", "Enlarge Twice"];
const pins: Revision[] = await Promise.all(variants.map(async name =>
  (await Bun.file(`libraries/graphics/variants/hugging-face/${name}/setup.json`).json()).nodes.model.settings.revision));

test.skipIf(pins.some(pin => missing(sources(pin)).length))("Cached Hugging Face models agree with Python on the figure", async () => {
  const picture = await decodeImage(await Bun.file("tests/images/figure.png").bytes());
  const run = (index: number, image = picture) => predict({ pin: pins[index], picture: image, gpu: false, words: ["cat", "person", "blue sky"] });
  const names = run(0), boxes = run(1), matches = run(2);
  expect(names.names?.[0]).toBe("mask");
  expect(names.scores?.[0]).toBeCloseTo(0.082855, 4);
  expect(boxes.names).toEqual(["clock"]);
  expect(boxes.scores?.[0]).toBeCloseTo(0.957234, 4);
  expect(boxes.positions?.[0][0]).toBeCloseTo(-0.059, 2);
  expect(boxes.positions?.[0][1]).toBeCloseTo(3.214, 2);
  expect(boxes.widths?.[0]).toBeCloseTo(51.259, 2);
  expect(boxes.heights?.[0]).toBeCloseTo(51.993, 2);
  [0.027835, 0.907382, 0.064784].forEach((score, i) => expect(matches.scores?.[i]).toBeCloseTo(score, 4));
  expect(run(3).depth?.data[0]).toBeCloseTo(0.15238, 2);
  expect(run(4).mask?.data[60 * 240 + 120]).toBeCloseTo(0.99792, 3);
  const data = Uint8Array.from({ length: 44 * 32 * 4 }, (_, i) => picture.data[((52 + Math.floor(i / 176)) * 240 + 94) * 4 + i % 176]);
  const enlarged = run(5, { width: 44, height: 32, data }).enlarged!;
  expect([enlarged.width, enlarged.height]).toEqual([88, 64]);
  const at = (32 * 88 + 44) * 4;
  expect([...enlarged.data.slice(at, at + 4)]).toEqual([214, 150, 120, 255]);
  const cutout = run(5, { width: 2, height: 1, data: Uint8Array.of(0, 0, 0, 0, 180, 80, 20, 255) }).enlarged!;
  expect([...cutout.data.filter((_, i) => i % 4 === 3)]).toEqual([0, 64, 191, 255, 0, 64, 191, 255]);
}, 120_000);
