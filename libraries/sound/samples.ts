import { delta, typeOf, type Sound, type Table } from "@gemma/core";
import { convert, leave, standard, stereo, type Channels, type Conversion, type Part } from "@gemma/core/blocks.ts";
import { soundKey, soundSpan } from "@gemma/core/internal.ts";

export const settle = (n: number) => Number.isFinite(n) && Math.abs(n) >= 1e-15 ? n : 0;

export function silence(rate = standard): Sound {
  return { rate, samples: stereo(soundSpan(rate).count) };
}

export interface Source { rate?: number; key?: string; conversion?: Conversion; tail?: { samples: Float32Array; from: number } }

export function incoming(sound: Sound | null, last?: Source | null, port = "sound"): { sound: Sound; source: Source; ended: boolean } | null {
  if (last?.key && last.key !== soundKey(port)) last = null;
  if (!sound) {
    if (!typeOf(port)) return null;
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

export function strips(sound: Table<readonly (Sound | null)[] | null | undefined>, levels?: Table<number>) {
  return Object.entries(sound).map(([name, list]) => {
    const parts: Part[] = [], key = soundKey(name);
    list?.forEach((block, i) => {
      if (block) {
        const id = Reflect.get(block, "id");
        parts.push([key + (id === undefined ? "." + i : ":" + id), block, levels?.[name] ?? 1]);
      }
    });
    return { name, parts };
  });
}

export function unplugged(sound: Table<unknown> | null, mixed: Sound, channels: Channels, previous?: Channels) {
  if (!previous) return;
  for (const key in previous) {
    const last = previous[key];
    if (!last.end || channels[key] || sound && Object.hasOwn(sound, key.split(/[.:]/, 1)[0])) continue;
    const end = leave(last.end, mixed.samples, mixed.rate);
    if (end) channels[key] = { source: last.source, rate: last.rate, gain: last.gain, fade: last.fade, end, waiting: 0 };
  }
}
