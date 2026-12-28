import { readFileSync } from "node:fs";
import { Tokenizer } from "@huggingface/tokenizers";
import type { Table } from "@gemma/core";
import { sources, speech, type Revision } from "./hub.ts";
import { features, type Settings } from "./hub-features.ts";
import { labels } from "./hub-model.ts";
import { collapse, transcribe, type Generation } from "./hub-words.ts";
import { floats, halfTensor, integers, open, start, tensor } from "./onnx-runtime.ts";

export interface Clip { readonly pin: Revision; readonly samples: Float32Array }
interface Config {
  readonly model_type: string; readonly id2label?: Table<string>; readonly problem_type?: string;
  readonly pad_token_id?: number; readonly conv_stride?: number[];
}

function waveform(samples: Float32Array, normalize?: boolean) {
  if (!normalize) return samples;
  const mean = samples.reduce((sum, x) => sum + x, 0) / samples.length;
  const variance = samples.reduce((sum, x) => sum + (x - mean) ** 2, 0) / samples.length;
  const scale = 1 / Math.sqrt(variance + 1e-7);
  return samples.map(x => (x - mean) * scale);
}

function load(pin: Revision) {
  const files = sources(pin), pair = pin.files[1].name.endsWith(".onnx"), first = pair ? 2 : 1;
  const json = (i: number) => JSON.parse(readFileSync(files[first + i].file, "utf8"));
  const config: Config = json(0), settings: Settings = json(1);
  if (settings.sampling_rate !== 16000) throw "Choose a model for sound at 16 kHz.";
  const ast = config.model_type === "audio-spectrogram-transformer";
  const prepare = pair || ast ? features(settings, pair) : undefined;
  const tokenizer = pair ? new Tokenizer(json(2), json(3)) : undefined;
  const generation: Generation | undefined = pair ? json(4) : undefined;
  const vocabulary: string[] = [];
  if (pin.task === speech && !pair) {
    const map: Table<number> = json(2);
    for (const [token, id] of Object.entries(map)) vocabulary[id] = token;
  }
  start();
  const session = open(readFileSync(files[0].file), false);
  try {
    const decoder = pair ? open(readFileSync(files[1].file), false) : undefined;
    const input = session.inputMetadata.find(field => field.name === (pair ? "input_features" : "input_values"));
    const mask = session.inputMetadata.some(field => field.name === "attention_mask");
    const values = input?.type === 10 ? halfTensor : tensor;
    const stride = config.conv_stride?.reduce((a, b) => a * b, 1);
    return {
      pin,
      dispose() { session.dispose(); decoder?.dispose(); },
      hear(samples: Float32Array) {
        const duration = samples.length / 16000;
        const band = prepare?.(samples);
        const sound = band ? values(band.values, ...band.shape) : values(waveform(samples, settings.do_normalize), 1, samples.length);
        if (decoder && tokenizer && generation) {
          const hidden = session.run({ input_features: sound }, { last_hidden_state: null }, {}).last_hidden_state;
          return transcribe(decoder, hidden, tokenizer, generation, duration);
        }
        const given = { input_values: sound, ...mask && { attention_mask: integers(new BigInt64Array(samples.length).fill(1n), 1, samples.length) } };
        const { logits } = session.run(given, { logits: null }, {});
        if (pin.task === speech) return collapse(logits, vocabulary, config.pad_token_id ?? 0, duration, stride ? stride / 16000 : duration / logits.dims[1]);
        return labels(floats(logits), { ...config, problem_type: config.problem_type ?? (ast ? "multi_label_classification" : undefined) });
      },
    };
  } catch (error) {
    session.dispose();
    throw error;
  }
}

let loaded: ReturnType<typeof load> | undefined;
export function hear({ pin, samples }: Clip) {
  if (loaded?.pin.commit !== pin.commit || loaded.pin.files[0].hash !== pin.files[0].hash) {
    loaded?.dispose();
    loaded = undefined;
    loaded = load(pin);
  }
  return loaded.hear(samples);
}

export type Heard = ReturnType<typeof hear>;
