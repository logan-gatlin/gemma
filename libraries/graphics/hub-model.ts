import { readFileSync } from "node:fs";
import type { Size, Table, Vector2 } from "@gemma/core";
import { Tokenizer } from "@huggingface/tokenizers";
import { sources, type Revision } from "./hub.ts";
import { prepare, type Processor } from "./hub-pixels.ts";
import { resample, type Image } from "./matte-pixels.ts";
import { floats, halfTensor, integers, open, portable, start, tensor, type Session } from "./onnx-runtime.ts";

type Pixels = ReturnType<typeof tensor | typeof halfTensor>;

export interface Order { readonly pin: Revision; readonly picture: Image; readonly gpu: boolean; readonly words?: readonly string[] }
interface Config {
  readonly upscale?: number; readonly patch_size?: number; readonly id2label?: Table<string>; readonly problem_type?: string;
  readonly model_type?: string; readonly text_config?: { readonly max_position_embeddings?: number };
  readonly reassemble_factors?: readonly number[];
}

function vocabulary(vocab: string, options: string, config: Config) {
  const settings = JSON.parse(readFileSync(options, "utf8"));
  const tokenizer = new Tokenizer(JSON.parse(readFileSync(vocab, "utf8")), settings);
  const pad = tokenizer.token_to_id(settings.pad_token?.content ?? settings.pad_token);
  if (pad === undefined) throw "This model lacks a padding token for words.";
  const limit = Math.min(settings.model_max_length ?? Infinity, config.text_config?.max_position_embeddings ?? 77);
  return (names: readonly string[]) => {
    if (!names.length || names.length > 256) throw "Choose between 1 and 256 words or phrases.";
    const rows = names.map(name => {
      if (name.length > 1024) throw "Use shorter words or phrases.";
      const { ids } = tokenizer.encode(`a photo of a ${name}.`, { add_special_tokens: true });
      if (ids.length > limit) throw "Use shorter words or phrases.";
      return ids;
    });
    const length = Math.max(...rows.map(row => row.length));
    const tokens = new BigInt64Array(rows.length * length).fill(BigInt(pad)), mask = new BigInt64Array(tokens.length);
    rows.forEach((row, i) => {
      tokens.set(row.map(BigInt), i * length);
      mask.fill(1n, i * length, i * length + row.length);
    });
    return { input_ids: integers(tokens, rows.length, length), attention_mask: integers(mask, rows.length, length) };
  };
}

function load(pin: Revision, gpu: boolean) {
  const [model, labels, processor, vocab, options] = sources(pin);
  const config: Config = JSON.parse(readFileSync(labels.file, "utf8"));
  let settings: Processor = JSON.parse(readFileSync(processor.file, "utf8"));
  if (settings.do_pad && settings.size_divisor && config.reassemble_factors) {
    const smallest = config.reassemble_factors.reduce((a, b) => Math.min(a, b), 1);
    settings = { ...settings, size_divisor: settings.size_divisor / smallest };
  }
  const encode = vocab && vocabulary(vocab.file, options.file, config);
  start();
  const session = open(readFileSync(model.file), gpu);
  const pixelType = session.inputMetadata.find(({ name }) => name === "pixel_values" || name === "input")?.type;
  const float16 = 10;
  return { session, config, settings, gpu, pin, encode, pixelsOf: pixelType === float16 ? halfTensor : tensor };
}

export function probabilities(logits: Float32Array) {
  const peak = logits.reduce((a, b) => Math.max(a, b), -Infinity);
  const scores = Array.from(logits, value => Math.exp(value - peak)), sum = scores.reduce((a, b) => a + b, 0);
  return scores.map(score => score / sum);
}

function classify(session: Session, pixels: Pixels, { id2label, problem_type }: Config) {
  const data = floats(session.run({ pixel_values: pixels }, { logits: null }, {}).logits);
  if (!(data instanceof Float32Array) || !data.length || !data.every(Number.isFinite) || !id2label || data.length !== Object.keys(id2label).length) throw "The scores don’t match this model’s labels.";
  const all = problem_type === "multi_label_classification" || data.length === 1 ? Array.from(data, value => 1 / (1 + Math.exp(-value))) : probabilities(data);
  const top = all.map((_, i) => i).sort((a, b) => all[b] - all[a]).slice(0, 5);
  return { names: top.map(i => id2label[i]), scores: top.map(i => all[i]) };
}

function pixelMask(session: Session, pixels: Pixels) {
  const mask = session.inputMetadata.find(input => input.name === "pixel_mask");
  if (!mask) return;
  const height = mask.shape[1] > 0 ? mask.shape[1] : pixels.dims[2], width = mask.shape[2] > 0 ? mask.shape[2] : pixels.dims[3];
  const int64 = 7;
  if (mask.type !== int64 || width * height > 16e6) throw "Gemma can’t use this model’s picture mask.";
  return integers(new BigInt64Array(width * height).fill(1n), 1, height, width);
}

function detect(session: Session, pixels: Pixels, { id2label }: Config, { width, height }: Size) {
  const mask = pixelMask(session, pixels), given = { pixel_values: pixels, ...mask && { pixel_mask: mask } };
  const { logits, pred_boxes: boxes } = session.run(given, { logits: null, pred_boxes: null }, {});
  const columns = logits.dims[2], data = floats(boxes), values = floats(logits);
  if (!id2label || columns < 2 || !(values instanceof Float32Array) || !(data instanceof Float32Array) ||
    values.length !== columns * data.length / 4 || !data.every(Number.isFinite) || !values.every(Number.isFinite)) throw "This model didn’t give boxes with names.";
  const found = [];
  for (let i = 0; i < data.length / 4; i++) {
    const scores = probabilities(values.subarray(i * columns, (i + 1) * columns));
    scores.pop();
    const index = scores.findIndex(score => score > 0.5);
    if (index < 0 || !id2label[index]) continue;
    const [x, y, w, h] = data.subarray(4 * i, 4 * i + 4);
    const position: Vector2 = [(x - 0.5) * width, (0.5 - y) * height];
    found.push({ name: id2label[index], score: scores[index], position, width: w * width, height: h * height });
  }
  found.sort((a, b) => b.score - a.score);
  return {
    names: found.map(item => item.name), scores: found.map(item => item.score), positions: found.map(item => item.position),
    widths: found.map(item => item.width), heights: found.map(item => item.height),
  };
}

function plane(session: Session, pixels: Pixels, image: Size, depth: boolean, prepared: ReturnType<typeof prepare>) {
  const name = depth ? "predicted_depth" : "output";
  const result = session.run({ [depth ? "pixel_values" : "input"]: pixels }, { [name]: null }, {})[name];
  let [height, width] = result.dims.slice(-2), data = floats(result);
  if (!(data instanceof Float32Array) || data.length !== width * height || !data.every(Number.isFinite)) throw "This model didn’t give one value per pixel.";
  const { target, xPad, yPad } = prepared;
  if (prepared.width !== target.width || prepared.height !== target.height) {
    if (width !== prepared.width || height !== prepared.height) data = resample({ data, width, height }, prepared.width, prepared.height);
    ({ width, height } = target);
    const crop = new Float32Array(width * height);
    for (let y = 0; y < height; y++) {
      const start = (y + yPad) * prepared.width + xPad;
      crop.set(data.subarray(start, start + width), y * width);
    }
    data = crop;
  }
  const values = resample({ data, width, height }, image.width, image.height);
  const low = depth ? data.reduce((a, b) => Math.min(a, b), Infinity) : 0;
  const high = depth ? data.reduce((a, b) => Math.max(a, b), -Infinity) : 1;
  for (let i = 0; i < values.length; i++) values[i] = Math.max(0, Math.min(1, (values[i] - low) / (high - low || 1)));
  return { width: image.width, height: image.height, data: values };
}

function enlarge(session: Session, pixels: Pixels, image: Image, scale?: number) {
  const [, , h, w] = pixels.dims;
  if (!scale || !Number.isInteger(scale) || scale < 1 || scale > 8) throw "This model doesn’t say how much it enlarges pictures.";
  if (image.width * image.height > 512 * 512 || w * h > 1024 * 1024) throw "Resize the picture to 512 × 512 or smaller before enlarging.";
  const { reconstruction } = session.run({ pixel_values: pixels }, { reconstruction: null }, {});
  const planes = floats(reconstruction), { dims } = reconstruction;
  const width = image.width * scale, height = image.height * scale, stride = w * scale, area = stride * h * scale;
  if (!(planes instanceof Float32Array) || dims[3] !== stride || planes.length !== 3 * area || !planes.every(Number.isFinite)) throw "This model didn’t give a larger picture.";
  const data = new Uint8ClampedArray(width * height * 4);
  const alpha = resample({ ...image, step: 4, offset: 3 }, width, height, 2);
  for (let y = 0, i = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const at = y * stride + x;
    const level = alpha[y * width + x];
    for (let c = 0; c < 3; c++) data[i++] = level ? 255 * planes[c * area + at] : 0;
    data[i++] = level;
  }
  return { width, height, data: new Uint8Array(data.buffer) };
}

let loaded: ReturnType<typeof load> | undefined;

export function predict({ pin, picture, gpu: wish, words = [] }: Order) {
  const gpu = wish && !portable;
  if (loaded?.pin.commit !== pin.commit || loaded.pin.files[0].hash !== pin.files[0].hash || loaded.gpu !== gpu) {
    loaded?.session.dispose();
    loaded = undefined;
    loaded = load(pin, gpu);
  }
  const { settings, session, config } = loaded, prepared = prepare(picture, settings, config.model_type === "yolos" ? config.patch_size : 1);
  const pixels = loaded.pixelsOf(prepared.values, 1, 3, prepared.height, prepared.width);
  if (loaded.encode) {
    const data = floats(session.run({ pixel_values: pixels, ...loaded.encode(words) }, { logits_per_image: null }, {}).logits_per_image);
    if (!(data instanceof Float32Array) || words.length !== data.length || !data.every(Number.isFinite)) throw "This model didn’t give a score per word.";
    return { names: words, scores: probabilities(data) };
  }
  if (pin.task === "depth-estimation") return { depth: plane(session, pixels, picture, true, prepared) };
  if (pin.task === "image-segmentation") return { mask: plane(session, pixels, picture, false, prepared) };
  if (pin.task === "image-to-image") return { enlarged: enlarge(session, pixels, picture, config.upscale) };
  if (pin.task === "object-detection") return detect(session, pixels, config, picture);
  return classify(session, pixels, config);
}

export type Result = ReturnType<typeof predict>;
