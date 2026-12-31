import type { Sound } from "@gemma/core";

export const rates = ["Auto", "24", "25", "29.97", "30"] as const;
type Rate = typeof rates[number];
interface Stamp { hours: number; minutes: number; seconds: number; frames: number; drop: boolean }
interface Format { fps: number; drop: boolean }
interface Anchor extends Format { frame: number; at: number; speed: number; interval: number }

const { abs, floor, max, min, round } = Math;
const ntsc = 30000 / 1001;
const perDay = ({ fps, drop }: Format) => round(fps) * 86400 - (drop ? 2592 : 0);
const wrap = (frame: number, format: Format) => {
  const day = perDay(format);
  const part = frame % day;
  return part < 0 ? part + day : part;
};

function count({ hours, minutes, seconds, frames, drop }: Stamp, fps: number) {
  if (hours > 23 || minutes > 59 || seconds > 59 || frames >= round(fps)) return null;
  if (drop && seconds === 0 && minutes % 10 && frames < 2) return null;
  const elapsed = hours * 60 + minutes;
  return (elapsed * 60 + seconds) * round(fps) + frames - (drop ? 2 * (elapsed - floor(elapsed / 10)) : 0);
}

export function label(seconds: number, { fps, drop }: Format) {
  let frame = floor(seconds * fps + 1e-7);
  if (drop) frame += 18 * floor(frame / 17982) + 2 * max(0, floor((frame % 17982 - 2) / 1798));
  const time = floor(frame / round(fps));
  const pair = (n: number) => String(n).padStart(2, "0");
  return [floor(time / 3600), floor(time / 60) % 60, time % 60, frame % round(fps)].map(pair);
}

interface Published { seconds?: number; now?: number; reader?: { anchor?: Anchor } | null }

function nearest(delta: number, format: Format) {
  const day = perDay(format);
  return delta - round(delta / day) * day;
}

export function follow(anchor: Anchor | undefined, now: number, last?: Published) {
  if (!anchor) return { seconds: undefined, locked: false, coasting: false };
  const { frame, fps, speed, interval } = anchor;
  const age = max(0, now - anchor.at), due = max(0.05, 1.5 * interval), limit = due + 0.5;
  const previous = last?.reader?.anchor;
  let target = frame + speed * min(age, limit) * fps;
  if (previous && last?.seconds != null && last.now !== undefined && previous.fps === fps && previous.drop === anchor.drop && previous.speed * speed > 0) {
    const from = last.seconds * fps, dt = max(0, min(now, anchor.at + limit) - last.now);
    const step = speed * dt * fps, error = nearest(target - from - step, anchor);
    const travel = nearest(frame - previous.frame, anchor) * Math.sign(speed);
    const expected = (anchor.at - previous.at) * max(abs(previous.speed), abs(speed)) * fps;
    const margin = fps * max(0.5, abs(speed) * 0.5);
    const leap = travel < -margin || travel > expected + margin && error * Math.sign(speed) > margin;
    if (!leap && abs(error) > 1e-8) {
      const correction = error * (1 - Math.exp(-dt / 0.1)), bound = abs(step) / 2;
      target = from + step + max(-bound, min(bound, correction));
    }
  }
  const seconds = wrap(target, anchor) / fps;
  return { seconds, locked: age <= due, coasting: speed !== 0 && age > due && age < limit };
}

interface Tape extends Stamp { at: number; direction: number }
interface Track {
  bits: Uint8Array; index: number; sync: number; reverse: number;
  sign: number; peak: number; edge: number; width: number; half: number;
  previous?: Tape; duration: number; intervals: number; fps?: number; anchor?: Anchor;
}

function track(last?: Track): Track {
  return last ? { ...last, bits: last.bits.slice() } : {
    bits: new Uint8Array(80), index: 0, sync: 0, reverse: 0,
    sign: 0, peak: 0, edge: 0, width: 0, half: 0, duration: 0, intervals: 0,
  };
}

function unlearn(track: Track) {
  track.intervals = 0;
  track.duration = 0;
  track.fps = undefined;
}

function recordedRate(track: Track, a: Tape, b: Tape, interval: number) {
  const crossing = b.frames === 0 && [23, 24, 29].includes(a.frames);
  track.duration += interval;
  const measured = ++track.intervals / track.duration;
  if (crossing && round(track.fps ?? 0) !== a.frames + 1) track.fps = a.frames + 1;
  if (round(track.fps ?? 30) === 30 && abs(measured - 30) < 0.25) {
    if (track.intervals < 4) return;
    track.fps = abs(measured - ntsc) < abs(measured - 30) ? ntsc : 30;
  }
  if (!track.fps) {
    if (abs(measured - 24) < 0.25) track.fps = 24;
    if (abs(measured - 25) < 0.25) track.fps = 25;
  }
  return track.fps;
}

function time(track: Track, at: number, direction: number, rate: Rate) {
  const { bits, index, previous } = track;
  const bit = (n: number) => bits[(index + (direction > 0 ? n : 79 - n)) % 80];
  function digit(n: number, mask: number) {
    const units = bit(n) + 2 * bit(n + 1) + 4 * bit(n + 2) + 8 * bit(n + 3);
    const tens = bit(n + 8) + 2 * bit(n + 9) + 4 * bit(n + 10);
    return units > 9 ? Infinity : units + 10 * (tens & mask);
  }
  const drop = !!bit(10), frames = digit(0, 3);
  const stamp = { at, direction, drop, frames, seconds: digit(16, 7), minutes: digit(32, 7), hours: digit(48, 3) };
  if (count(stamp, 30) === null) return;
  track.previous = stamp;
  if (!previous || previous.direction !== direction || previous.drop !== drop) return unlearn(track);
  const interval = at - previous.at;
  if (interval <= 0 || abs(interval - 80 * track.width) > interval * 0.3) return unlearn(track);
  const [a, b] = direction > 0 ? [previous, stamp] : [stamp, previous];
  const fps = drop || rate === "29.97" ? ntsc : rate === "Auto" ? recordedRate(track, a, b, interval) : Number(rate);
  if (!fps) return;
  const first = count(a, fps), second = count(b, fps);
  if (first === null || second === null) return unlearn(track);
  const format = { fps, drop }, step = wrap(second - first, format);
  if (step > 1) return unlearn(track);
  const frame = direction > 0 ? second + step : first;
  track.anchor = { ...format, frame, at, interval, speed: direction * step / (interval * fps) };
}

function edge(track: Track, at: number, rate: Rate) {
  const length = at - track.edge;
  track.edge = at;
  if (!track.width || length > track.width * 1.55 || length < track.width * 0.32) {
    track.width = length;
    track.index = track.half = track.reverse = track.sync = 0;
    unlearn(track);
    track.previous = undefined;
    return;
  }
  const short = length < track.width * 0.74;
  if (short && !track.half) {
    track.half = length;
    return;
  }
  if (!short && track.half) track.index = track.reverse = track.sync = 0;
  track.width += 0.1 * (length + (short ? track.half : 0) - track.width);
  track.half = 0;
  const bit = Number(short);
  track.bits[track.index++ % 80] = bit;
  track.sync = (track.sync << 1 | bit) & 0xffff;
  if (track.sync === 0x3ffd && track.index >= 80) time(track, at, 1, rate);
  if (track.reverse && !--track.reverse) time(track, at, -1, rate);
  if (track.sync === 0xbffc) track.reverse = 64;
}

interface Audio { rate: number; tracks: Track[]; anchor?: Anchor }
function best([left, right]: (Anchor | undefined)[]) {
  return !left || right && right.at > left.at + left.interval ? right : left;
}

export function ltc(last: Audio | undefined, sound: Sound | undefined, now: number, rate: Rate, first?: number): Audio {
  const visible = last?.tracks.map(t => t.anchor) ?? [];
  if (!sound) return { rate: 0, tracks: [], anchor: best(visible) ?? last?.anchor };
  const { samples, rate: hz } = sound, start = first ?? now - samples.length / (2 * hz);
  const tracks = [0, 1].map(channel => {
    const t = track(last?.rate === hz ? last.tracks[channel] : undefined);
    for (let i = channel; i < samples.length; i += 2) {
      const value = samples[i];
      t.peak = max(0.0001, t.peak * 0.998, abs(value));
      if (abs(value) < t.peak * 0.08 || value * t.sign > 0) continue;
      t.sign = value > 0 ? 1 : -1;
      const at = start + (i - channel) / (2 * hz);
      edge(t, at, rate);
      if (at <= now) visible[channel] = t.anchor;
    }
    return t;
  });
  return { rate: hz, tracks, anchor: best(visible) ?? last?.anchor };
}

interface Midi {
  parts: number[]; direction: number; began: number; received: number; spacing: number;
  history: number[]; anchor?: Anchor;
}

function locate(hour: number, minutes: number, seconds: number, frames: number) {
  const fps = [24, 25, ntsc, 30][hour >> 5], drop = fps === ntsc;
  if (!fps) return null;
  const frame = count({ hours: hour & 31, minutes, seconds, frames, drop }, fps);
  return frame === null ? null : { frame, fps, drop };
}

function restart(anchor?: Anchor): Midi {
  return { parts: [], history: [], direction: 0, began: 0, received: 0, spacing: 0, anchor };
}

function timeout({ spacing, history, anchor }: Midi) {
  if (spacing) return 3 * spacing;
  return history.length && anchor ? 2.5 * max(anchor.interval, 2 / anchor.fps) : Infinity;
}

export function mtc(last: Midi | undefined, messages: readonly Uint8Array[], now: number, continuous = true): Midi {
  let state = last && continuous ? { ...last, parts: last.parts.slice() } : restart(last?.anchor);
  if (state.parts.length && now - state.received > timeout(state)) state = restart(state.anchor);
  for (const m of messages) {
    if (m.length === 10 && m[0] === 0xf0 && m[1] === 0x7f && m[3] === 1 && m[4] === 1 && m[9] === 0xf7) {
      const place = locate(m[5], m[6], m[7], m[8]);
      if (place) state = restart({ ...place, at: now, speed: 0, interval: 0 });
      continue;
    }
    if (m.length !== 2 || m[0] !== 0xf1 || m[1] >= 128) continue;
    const index = m[1] >> 4, value = m[1] & 15;
    if (state.parts.length && index !== (state.direction > 0 ? state.parts.length : 7 - state.parts.length)) state = restart(state.anchor);
    if (!state.parts.length) {
      if (index !== 0 && index !== 7) continue;
      state.direction = index ? -1 : 1;
      state.began = now;
      state.spacing = 0;
    } else if (now > state.received) {
      const spacing = now - state.received;
      if (state.spacing > 3 * spacing) {
        state = restart(state.anchor);
        continue;
      }
      state.spacing = spacing;
    }
    state.received = now;
    state.parts.push(value);
    if (state.parts.length < 8) continue;
    const n = state.direction > 0 ? state.parts : state.parts.reverse();
    state.parts = [];
    const byte = (i: number) => n[i] | n[i + 1] << 4;
    const place = locate(byte(6), byte(4), byte(2), byte(0));
    if (!place) continue;
    const { fps } = place, { direction, anchor } = state;
    const frame = wrap(place.frame + (direction > 0 ? 2 : 0), place);
    const next = anchor && anchor.fps === fps && anchor.speed * direction > 0
      && frame === wrap(anchor.frame + 2 * direction, anchor) && state.began - anchor.at <= timeout(state);
    const history = next ? state.history.slice(-4) : [];
    const step = history.length && (now - history[0]) / history.length;
    const interval = step || (now - state.began) * 8 / 7 || 2 / fps;
    state.history = [...history, now];
    state.anchor = { ...place, frame, at: now, interval, speed: 2 * direction / (fps * interval) };
  }
  return state;
}
