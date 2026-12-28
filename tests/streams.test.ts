import { expect, test } from "bun:test";
import { Stream } from "../src/streams.ts";
import type { Clock, Clocks } from "../src/types.ts";
import type { Sound } from "../libraries/core/index.ts";

test("remote sound stays live across clock drift, bursts and a break", () => {
  const stream = new Stream(() => {});
  const clocks = { span: () => ({ count: 480 }) } as Clocks;
  const rate = 48000;
  let sent = 0, last = 0, peak = 0, late = 0, gaps = 0;
  const current = { rate, samples: new Float32Array(0) };
  for (let ms = 10; ms <= 65000; ms += 10) {
    const until = ms - 140;
    if (ms % 1000 >= 60) while (sent + 10 <= until) {
      sent += 10;
      if (ms >= 60000 && ms < 62000) continue;
      const samples = new Float32Array(962);
      for (let i = 0; i < 481; i++) {
        samples[2 * i] = Math.sin((sent / 10 * 481 + i) * 0.035);
        samples[2 * i + 1] = sent;
      }
      stream.take({ rate, samples }, sent);
    }
    const { samples } = stream.read(current, clocks, { hz: 100, ms } as Clock) as Sound;
    for (let i = 0; i < samples.length; i += 2) {
      peak = Math.max(peak, Math.abs(samples[i] - last));
      last = samples[i];
      if (ms < 500 || ms >= 60000 && ms < 62500) continue;
      if (!samples[i + 1]) gaps++;
      late = Math.max(late, ms - samples[i + 1]);
    }
    if (ms === 61500) expect(samples.every(v => !v)).toBe(true);
  }
  expect(gaps).toBe(0);
  expect(peak).toBeLessThan(0.08);
  expect(late).toBeLessThan(350);
});

test("missing sound fades at the gap without repeating the tail", () => {
  const clocks = { span: () => ({ count: 480 }) } as Clocks;
  const rate = 48000;
  for (const missing of [1, 20, 100]) {
    const stream = new Stream(() => {});
    let last = 0, peak = 0, stamp = 0, reversals = 0;
    for (let block = 0; block < 300; block++) {
      const samples = new Float32Array(960);
      for (let i = 0; i < 480; i++) {
        samples[2 * i] = Math.sin((480 * block + i) * 2 * Math.PI * 437 / rate);
        samples[2 * i + 1] = block;
      }
      const sound = { samples, rate };
      if (block < 100 || block >= 100 + missing) stream.take(sound, block * 10);
      const out = stream.read(sound, clocks, { hz: 100, ms: block * 10 + 140 } as Clock) as Sound;
      for (let i = 0; i < samples.length; i += 2) {
        peak = Math.max(peak, Math.abs(out.samples[i] - last));
        last = out.samples[i];
      }
      const at = out.samples[481];
      if (at && at < stamp) reversals++;
      if (at) stamp = at;
      if (missing === 100 && block === 130) expect(out.samples.every(v => !v)).toBe(true);
    }
    expect(reversals).toBe(0);
    expect(peak).toBeLessThan(0.08);
    expect(stamp).toBeGreaterThan(270);
  }
});

test("more sound arriving during a fade cannot jump to full volume", () => {
  const stream = new Stream(() => {});
  const clocks = { span: () => ({ count: 480 }) } as Clocks;
  const sound = { rate: 48000, samples: new Float32Array(960) };
  let last = 0, peak = 0, sent = 0;
  for (let tick = 1; tick <= 100; tick++) {
    if (tick % 10) {
      sent++;
      for (let i = 0; i < 480; i++) sound.samples[i * 2] = Math.sin((480 * sent + i) * 2 * Math.PI * 437 / sound.rate);
      stream.take(sound, sent * 10);
    }
    const out = stream.read(sound, clocks, { hz: 100, ms: tick * 10 } as Clock) as Sound;
    for (let i = 0; i < out.samples.length; i += 2) {
      peak = Math.max(peak, Math.abs(out.samples[i] - last));
      last = out.samples[i];
    }
  }
  expect(peak).toBeGreaterThan(0.05);
  expect(peak).toBeLessThan(0.08);
});
