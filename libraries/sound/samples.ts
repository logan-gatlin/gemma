import { delta, type Sound, type Table } from "@gemma/core";
import { convert, leave, standard, stereo, type Channels, type Conversion, type Part } from "@gemma/core/blocks.ts";
import { soundKey, soundSpan, typeOf } from "@gemma/core/internal.ts";

export const settle = (n: number) => Number.isFinite(n) && Math.abs(n) >= 1e-15 ? n : 0;

export function silence(rate = standard): Sound {
  return { rate, samples: stereo(soundSpan(rate).count) };
}

export interface Source { rate?: number; key?: string; conversion?: Conversion; tail?: { samples: Float32Array; from: number } }

interface Input { sound: Sound; source: Source; ended: boolean }

export function incoming(sound: Sound, last?: Source, port?: string): Input;
export function incoming(sound: Sound | undefined, last?: Source, port?: string): Input | undefined;
export function incoming(sound: Sound | undefined, last?: Source, port = "sound"): Input | undefined {
  if (last?.key && last.key !== soundKey(port)) last = undefined;
  if (!sound) {
    if (!typeOf(port)) return;
    const block = silence(last?.rate), { samples } = block, source: Source = { rate: block.rate, ...last?.key && { key: last.key } };
    let tail = last?.tail;
    if (!samples.length && last?.conversion) source.conversion = last.conversion;
    else if (last?.conversion) {
      const { source: rate, delay } = last.conversion;
      tail = { samples: convert({ rate, samples: stereo(0) }, block.rate, last.conversion, delay * 2).sound.samples, from: 0 };
    }
    if (tail) {
      const from = tail.from + samples.length;
      samples.set(tail.samples.subarray(tail.from, from));
      if (from < tail.samples.length) source.tail = { samples: tail.samples, from };
    }
    return { sound: block, source, ended: !source.conversion && !source.tail };
  }
  delta();
  if (sound.rate >= 8000 && sound.rate <= 192000) return { sound, source: { rate: sound.rate }, ended: false };
  const block = convert(sound, standard, last?.conversion);
  return { sound: block.sound, ended: false, source: { rate: standard, ...block.state && { key: soundKey(port), conversion: block.state } } };
}

export type Sounds = Sound | readonly Sound[] | undefined;

export function strips(sound: readonly Sounds[], names: readonly string[], levels?: Table<number>) {
  return sound.map((input, i) => {
    const name = names[i] ?? "sound" + i, key = soundKey(name), gain = levels?.[name] ?? 1;
    const list = !input ? [] : "samples" in input ? [input] : input;
    const parts = list.map((block, i): Part => [key + "." + i, block, gain]);
    return { name, parts };
  });
}

export function unplugged(mixed: Sound, channels: Channels, previous: Channels) {
  for (const key in previous) {
    const last = previous[key];
    if (!last.end || channels[key]) continue;
    const end = leave(last.end, mixed.samples, mixed.rate);
    if (end) channels[key] = { source: last.source, rate: last.rate, gain: last.gain, fade: last.fade, end, waiting: 0 };
  }
}
