import { expect, test } from "bun:test";
import { follow, label, ltc, mtc } from "../libraries/devices/timecode.ts";

const ntsc = 30000 / 1001;
function tape(fps: number, speed: number, drop: boolean, rate: number, start = 4198 * Math.round(fps), count = 2 * Math.round(fps)) {
  const nominal = Math.round(fps), levels: number[] = [];
  let level = 0.12;
  for (let i = start; i < start + count; i++) {
    const f = i % nominal, s = Math.floor(i / nominal);
    const bcd = (n: number) => (Math.floor(n / 10) << 8) + n % 10;
    const bits = [bcd(f) | (drop ? 1024 : 0), bcd(s % 60), bcd(Math.floor(s / 60) % 60), bcd(Math.floor(s / 3600)), 0xbffc];
    for (const word of bits) for (let bit = 0; bit < 16; bit++) {
      levels.push(level = -level);
      if (word & (1 << bit)) level = -level;
      levels.push(level);
    }
  }
  if (speed < 0) levels.reverse();
  const period = rate / (160 * fps * Math.abs(speed));
  let smooth = 0;
  const data = new Float32Array(2 * Math.round(levels.length * period));
  for (let i = 0; i < data.length / 2; i++) {
    smooth += 0.65 * (levels[Math.floor(i / period)] - smooth);
    data[2 * i + 1] = smooth + 0.002 * Math.sin(i) + 0.01;
  }
  return data;
}

test("LTC on one stereo channel follows a changing clock through block boundaries and a dropout", () => {
  for (const [fps, drop] of [[24, false], [25, false], [30, false], [ntsc, true], [ntsc, false]] as const) {
    for (const speed of [-2, -0.5, 0.5, 1, 2]) {
      const rate = speed === 1 ? 44100 : 48000, data = tape(fps, speed, drop, rate);
      const setting = fps === ntsc && !drop ? "29.97" : "Auto";
      let state: ReturnType<typeof ltc> | undefined;
      for (let i = 0; i < data.length; i += 794) {
        const samples = data.subarray(i, i + 794);
        state = ltc(state, { samples, rate }, (i + samples.length) / (2 * rate), setting);
      }
      const now = data.length / (2 * rate), anchor = state?.anchor, end = follow(anchor, now);
      const start = (4198 * Math.round(fps) - (drop ? 126 : 0)) / fps;
      const seconds = start + (speed < 0 ? 0 : 2 * Math.round(fps) / fps);
      expect(end.locked).toBe(true);
      expect(anchor?.fps).toBe(fps);
      expect(end.seconds).toBeCloseTo(seconds, 3);
      const lost = follow(ltc(state, undefined, now + 0.22, setting).anchor, now + 0.22);
      expect(lost.locked).toBe(false);
      expect(lost.coasting).toBe(true);
      expect(lost.seconds).toBeCloseTo(seconds + speed * 0.22, 2);
      expect(follow(anchor, now + 1)).toEqual(follow(anchor, now + 3));
    }
  }
  const rate = 48000;
  let reader: ReturnType<typeof ltc> | undefined, now = 0;
  for (const fps of [ntsc, 30, ntsc]) {
    for (const offset of [25, 26, 27, 28]) {
      const start = 108000 + offset, samples = tape(fps, 1, false, rate, start, 120);
      reader = ltc(reader, { rate, samples: new Float32Array(rate * 2) }, ++now, "Auto");
      now += samples.length / (2 * rate);
      reader = ltc(reader, { rate, samples }, now, "Auto");
      expect(reader.anchor?.fps).toBe(fps);
      expect(follow(reader.anchor, now).seconds).toBeCloseTo((start + 120) / fps, 3);
    }
  }
  const data = tape(25, 1, false, rate, 0);
  for (const fps of [24, 25, 30, 60]) {
    let state: ReturnType<typeof ltc> | undefined;
    for (let tick = 0; tick <= fps; tick++) {
      const first = tick * rate / fps, samples = data.subarray(2 * first, 2 * (first + rate / fps));
      state = ltc(state, { samples, rate }, tick / fps, "Auto", first / rate);
      if (tick >= fps - 1) expect(follow(state.anchor, tick / fps).seconds).toBeCloseTo(tick / fps, 4);
    }
  }
});

function quarters(type: number, frame: number, reverse: boolean) {
  const fps = [24, 25, 30, 30][type], seconds = 40 + Math.floor(frame / fps);
  frame = (frame % fps + fps) % fps;
  const nibbles = [frame & 15, frame >> 4, seconds & 15, seconds >> 4, 5, 0, 1, type << 1];
  const packets = nibbles.map((n, i) => Uint8Array.of(0xf1, i << 4 | n));
  return reverse ? packets.reverse() : packets;
}

test("MTC assembles complete runs in either direction and compensates forward quarter frames", () => {
  for (const [type, fps] of [24, 25, ntsc, 30].entries()) {
    for (const speed of [-2, -0.5, 0.5, 2]) {
      const packets = quarters(type, 12, speed < 0);
      const partial = mtc(undefined, packets.slice(1), 0);
      expect(partial.anchor).toBeUndefined();
      const first = mtc(partial, packets.slice(0, 5), 0.98);
      const next = mtc(first, packets.slice(5), 1);
      const step = 2 / (fps * Math.abs(speed)), at = 1 + step;
      const { anchor } = mtc(next, quarters(type, speed < 0 ? 10 : 14, speed < 0), at);
      const frame = (3940 * Math.round(fps)) + (speed < 0 ? 10 : 16) - (type === 2 ? 118 : 0);
      expect(follow(anchor, at).seconds).toBeCloseTo(frame / fps, 6);
      expect(follow(anchor, at + 0.2).seconds).toBeCloseTo(frame / fps + speed * 0.2, 6);
    }
  }
  for (const direction of [1, -1]) {
    let reader: ReturnType<typeof mtc> | undefined, last: Parameters<typeof follow>[2], rises = 0;
    const packets = Array.from({ length: 38 }, (_, i) => quarters(1, direction * i * 2, direction < 0)).flat();
    for (let tick = 0, i = 0; tick <= 90; tick++) {
      const messages = [], now = tick / 30;
      for (; i / 100 <= now; i++) if (i < 80 || i >= 120) messages.push(packets[i]);
      reader = mtc(reader, messages, now);
      const { seconds } = follow(reader.anchor, now, last);
      if (last?.seconds != null) {
        expect(direction * (seconds! - last.seconds)).toBeGreaterThanOrEqual(0);
        if (last.seconds <= 3941.29 && seconds! > 3941.29) rises++;
      }
      last = { reader, now, seconds };
    }
    expect(rises).toBe(direction > 0 ? 1 : 0);
  }
  for (const [spacing, gap] of [[0.16, 0], [0.01, 0.72]]) {
    let reader: ReturnType<typeof mtc> | undefined;
    for (const [i, packet] of [...quarters(1, 0, false), ...quarters(1, 2, false)].entries()) {
      reader = mtc(reader, [packet], spacing * i + (i >= 8 ? gap : 0));
    }
    expect(reader?.anchor?.speed).toBeCloseTo(0.01 / spacing, 6);
    expect(follow(reader?.anchor, 15 * spacing + gap + 0.7).locked).toBe(!gap);
  }
});

test("MTC locates exactly at a drop-frame minute, rejects omitted labels and keeps tenth minutes", () => {
  const full = (minute: number, frame: number) => Uint8Array.of(0xf0, 0x7f, 0x7f, 1, 1, 64, minute, 0, frame, 0xf7);
  for (const [minute, n, frame] of [[1, 2, 1800], [10, 0, 17982]]) {
    const { anchor } = mtc(undefined, [full(minute, n)], 0);
    expect(follow(anchor, 5).seconds).toBeCloseTo(frame / ntsc, 6);
    expect(label(frame / ntsc, anchor!)).toEqual(["00", minute === 1 ? "01" : "10", "00", n ? "02" : "00"]);
  }
  expect(mtc(undefined, [full(1, 1)], 0).anchor).toBeUndefined();
  const locate = Uint8Array.of(0xf0, 0x7f, 0x7f, 1, 1, 0x60, 0, 1, 28, 0xf7);
  const reader = mtc(undefined, quarters(1, 12, false), 0);
  const last = { reader, now: 0, seconds: follow(reader.anchor, 0).seconds };
  expect(follow(mtc(reader, [locate], 0.01).anchor, 0.01, last).seconds).toBeCloseTo(58 / 30, 6);
});
