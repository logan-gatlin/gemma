import { expect, test } from "bun:test";
import { predict } from "../libraries/graphics/hub-model.ts";
import { Listener, mono } from "../libraries/graphics/hub-listen.ts";
import { collapse } from "../libraries/graphics/hub-words.ts";
import { sources, type Revision } from "../libraries/graphics/hub.ts";
import { decodeImage } from "../libraries/graphics/image-file.ts";
import { missing } from "../libraries/graphics/onnx-runtime.ts";

const variants = ["Name a Picture", "Find Objects", "Match Words", "Depth Anything", "Portrait Mask", "Enlarge Twice"];
const pins: Revision[] = await Promise.all(variants.map(async name =>
  (await Bun.file(`libraries/graphics/variants/hugging-face/${name}/setup.json`).json()).nodes.model.settings.revision));

test("Speech keeps the voice band and rejects frequencies past 8 kHz across block boundaries", () => {
  for (const rate of [44100, 48000, 96000]) {
    const convert = mono(rate), output = new Float32Array(8000);
    const tone = (hz: number, i: number) => Math.sin(2 * Math.PI * hz * i / rate);
    const samples = Float32Array.from({ length: rate }, (_, i) => tone(1000, i >> 1) + tone(8100, i >> 1));
    let at = 0;
    for (let i = 0; i < samples.length; i += 734) {
      const block = convert.read(samples.subarray(i, i + 734));
      output.set(block, at);
      at += block.length;
    }
    expect(at).toBe(8000);
    let error = 0;
    for (let i = 160; i < at; i++) error += (output[i] - Math.sin(2 * Math.PI * (i - convert.delay) / 16)) ** 2;
    expect(Math.sqrt(error / (at - 160))).toBeLessThan(0.000003);
  }
});

const voiced = (samples: number) => Float32Array.from({ length: samples * 2 }, (_, i) => 0.2 * Math.sin((i >> 1) * 0.1));

test("Speech revises the draft, keeps completed phrases and skips quiet windows", async () => {
  const stream = new Listener("file", true, true);
  let at = 0, calls = 0;
  const say = async (count: number, word: string) => {
    const block = { rate: 16000, samples: word ? voiced(count) : new Float32Array(2 * count) };
    const result = await stream.update(block, at, count, () => true, async () => {
      calls++;
      const text = word || "hello";
      return { text, pieces: [{ text, start: 0, end: 0.4 }] };
    });
    at += count;
    if (!("text" in result)) throw Error();
    return result;
  };
  await say(32000, "");
  expect(calls).toBe(0);
  expect((await say(16000, "help")).partial).toBe("help");
  const fixed = await say(32000, "");
  expect(fixed.text).toBe("hello");
  expect(calls).toBe(2);
  const next = await say(16000, "again");
  expect(next.text).toBe("hello again");
  expect(next.starts[0]).toBe(fixed.starts[0]);
  expect(next.starts[1]).toBeGreaterThan(fixed.ends[0]);
});

test("An agreement survives the moving window and the cut finishes a short word", async () => {
  const stream = new Listener("film", true, true);
  let calls = 0;
  const say = async (from: number, count: number, last = false) => {
    const result = await stream.update({ rate: 16000, samples: voiced(count) }, from, count, () => true, async samples => {
      calls++;
      const words = Array.from({ length: Math.floor(samples.length / 8000) }, (_, i) => {
        const n = Math.round((from + count - samples.length) / 8000) + i;
        return { text: String(n), start: i * 0.5, end: (i + 1) * 0.5 };
      });
      return { text: words.map(w => w.text).join(" "), pieces: words };
    }, last);
    if (!("text" in result)) throw Error();
    return result;
  };
  let previous = "";
  for (let i = 0; i < 250; i++) {
    const made = await say(i * 640, 640);
    expect(made.text.startsWith(previous)).toBe(true);
    previous = made.text.slice(0, made.text.length - made.partial.length).trim();
  }
  expect(previous.startsWith("0 1 2 3 4 5 6 7 8 9")).toBe(true);
  const n = calls;
  const final = await say(120 * 16000, 11632, true);
  expect(calls).toBe(n + 2);
  expect(final.partial).toBe("");
  expect(final.starts.at(-1)).toBeGreaterThanOrEqual(120);
  expect(final.ends.at(-3)).toBeLessThan(11);
});

test("CTC collapses word-start repeats before splitting the words", () => {
  const data = new Float32Array(24);
  [1, 1, 2, 0, 3, 3].forEach((token, i) => { data[4 * i + token] = 1; });
  const result = collapse({ type: "float32", data, dims: [1, 6, 4], location: "cpu" }, ["", "▁HEL", "LO", "▁YOU"], 0, 0.12, 0.02);
  expect(result.text).toBe("HELLO YOU");
  expect(result.pieces).toEqual([{ text: "HELLO", start: 0, end: 0.06 }, { text: "YOU", start: 0.08, end: 0.12 }]);
});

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
