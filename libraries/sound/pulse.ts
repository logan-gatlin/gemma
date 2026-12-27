import type { Sound } from "@gemma/core";
import { past } from "@gemma/core/blocks.ts";
import { clamp } from "@gemma/core/internal.ts";
import { levels, scale } from "./analysis.ts";

const { PI, abs, cos, exp, floor, log2, max, min, round, sin } = Math;
export const slowest = 40, fastest = 240;
const size = 4096, edges = scale(24), waves = 4, most = waves * fastest, fine = 8;
const memory = 5, lately = 1.2, look = 0.1, late = 0.017, patience = 8, family = [0.5, 1, 2];
const needed = 34, kept = 18, better = 1.25, wait = 3;

export interface Pulse {
  readonly heard: Sound; readonly rest: number; readonly levels: readonly number[] | null; readonly mean: number; readonly time: number;
  readonly bank: Float64Array; readonly sum: number; readonly square: number; readonly fold: Float64Array; readonly recent: number;
  readonly tempo: number | null; readonly beats: number; readonly pace: number; readonly proof: number; readonly trust: number;
  readonly rival: number; readonly rivalry: number; readonly astray: number;
}
type Draft = { -readonly [K in keyof Pulse]: Pulse[K] };

const start = (heard: Sound): Pulse => ({
  heard, rest: 0, levels: null, mean: 0, time: 0, bank: new Float64Array(2 * most + 2), sum: 0, square: 0, fold: new Float64Array(2 * fine), recent: 0,
  tempo: null, beats: 0, pace: 0, proof: 0, trust: 0, rival: 1, rivalry: 0, astray: 0,
});

const loud = (level: number) => 10 ** (1.5 * (level - 1));
function onset(before: readonly number[], now: readonly number[]) {
  let rise = 0, whole = 0;
  now.forEach((level, i) => {
    const n = loud(level);
    whole += n;
    rise += max(0, n - loud(before[i]));
  });
  return max(0, rise - 0.03 * whole);
}

let turning: { readonly step: number; readonly across: Float64Array; readonly down: Float64Array } | undefined;
function turns(step: number) {
  if (turning?.step === step) return turning;
  const table = (f: (angle: number) => number) => Float64Array.from({ length: most + 1 }, (_, i) => f(2 * PI * i / 60 * step));
  return turning = { step, across: table(cos), down: table(sin) };
}

function spin(at: Float64Array, i: number, angle: number, by = 1, add = 0) {
  const re = at[i], im = at[i + 1], c = cos(angle), s = sin(angle);
  at[i] = by * (re * c - im * s) + add;
  at[i + 1] = by * (re * s + im * c);
}

function gather(p: Draft, hit: number, step: number) {
  const { across, down } = turns(step), { bank, fold } = p, keep = exp(-step / memory);
  for (let i = 10, at = 20; i <= most; i++, at += 2) {
    const re = bank[at], im = bank[at + 1], c = across[i], s = down[i];
    bank[at] = keep * (re * c - im * s) + hit;
    bank[at + 1] = keep * (re * s + im * c);
  }
  p.sum = keep * p.sum + max(0, hit);
  p.square = keep * keep * p.square + hit * hit;
  p.time += step;
  if (p.tempo === null) return;
  p.beats += p.tempo / 60 * step;
  const close = exp(-step / lately);
  for (let k = 1; k <= fine; k++) {
    const at = 2 * k - 2, angle = 2 * PI * k * p.beats;
    fold[at] = close * fold[at] + hit * cos(angle);
    fold[at + 1] = close * fold[at + 1] + hit * sin(angle);
  }
  p.recent = close * p.recent + max(0, hit);
}

function shape(at: Float64Array, places: readonly number[], where: number) {
  let sum = 0;
  places.forEach((i, k) => sum += at[i] * cos(2 * PI * (k + 1) * where) + at[i + 1] * sin(2 * PI * (k + 1) * where));
  return sum / places.length;
}
function peak(from: number, to: number, count: number, height: (where: number) => number) {
  const step = (to - from) / count;
  let top = -Infinity, at = from;
  for (let i = 0; i <= count; i++) {
    const n = height(from + i * step);
    if (n > top) [top, at] = [n, from + i * step];
  }
  const a = height(at - step), b = height(at + step), bend = a - 2 * top + b;
  return { at: bend < 0 ? at + step * clamp((a - b) / (2 * bend), -0.5, 0.5) : at, top };
}
const harmonics = (tempo: number) => Array.from({ length: waves }, (_, k) => 2 * round(tempo * (k + 1)));
const own = Array.from({ length: fine }, (_, k) => 2 * k);

const powers = new Float64Array(most + 2);
function power(tempo: number) {
  const i = floor(tempo), t = tempo - i;
  return i < most ? powers[i] + t * (powers[i + 1] - powers[i]) : 0;
}
function worth(tempo: number) {
  const beat = power(tempo), half = power(2 * tempo), room = beat + half;
  let sum = room + min(room, power(3 * tempo)) + 0.4 * power(4 * tempo);
  for (let j = 1; j < 16; j++) if (j % 4 && j !== 2) sum += (j % 2 ? 0.4 : 0.5) * min(room, power(tempo * j / 4));
  return sum * exp(-2 * log2(tempo / 113) ** 2);
}

const near = (a: number, b: number, by = 0.06) => abs(log2(a / b)) < by;
function best(bank: Float64Array) {
  for (let i = 0; i <= most; i++) powers[i] = bank[2 * i] ** 2 + bank[2 * i + 1] ** 2;
  const all = Array.from({ length: 2 * (fastest - slowest) + 1 }, (_, i) => ({ tempo: slowest + i / 2, worth: worth(slowest + i / 2) }));
  const first = all.reduce((a, b) => b.worth > a.worth ? b : a);
  const others = all.filter(({ tempo }) => !family.some(k => near(tempo, k * first.tempo, 0.08)));
  return { ...first, clear: first.worth > 1.2 * max(...others.map(({ worth }) => worth)) };
}

function proof({ bank, sum, square }: Pulse, tempo: number) {
  const found = harmonics(tempo).reduce((sum, i) => sum + bank[i] ** 2 + bank[i + 1] ** 2, 0);
  return square && (found / sum) ** 2 / square;
}

function settle(p: Draft, tempo: number) {
  const { bank, fold } = p, places = harmonics(tempo), height = (where: number) => shape(bank, places, where), ratio = p.tempo ? tempo / p.tempo : 0;
  const { at } = near(ratio, 2) ? { at: 2 * p.beats } : near(ratio, 0.5) ? peak(p.beats / 2, p.beats / 2 + 0.5, 1, height) : peak(0, 1, 32, height);
  p.tempo = tempo;
  p.pace = tempo;
  p.beats = at + round(p.beats - at);
  fold.fill(0);
  places.forEach((i, k) => {
    fold[2 * k] = bank[i];
    fold[2 * k + 1] = -bank[i + 1];
    spin(fold, 2 * k, 2 * PI * (k + 1) * at);
  });
  p.recent = p.sum;
  p.rivalry = p.astray = 0;
}

const told = (tempo: number, wish: number | null) => wish && [...family, 0.25, 4].map(k => k * tempo).find(n => near(n, wish, 0.16)) || tempo;

function judge(p: Draft, wish: number | null) {
  if (p.time < 1.6 || p.sum < 0.1) return;
  const found = best(p.bank), tempo = told(found.tempo, wish), before = p.tempo;
  if (before !== null) {
    const places = harmonics(before), height = (where: number) => shape(p.bank, places, where);
    const top = peak(0, 1, 32, height), here = peak(p.beats - 0.1, p.beats + 0.1, 8, height), off = top.at - p.beats;
    p.astray = top.top > better * here.top && abs(off - round(off)) > 0.15 ? p.astray + look : 0;
    if (p.astray >= wait) settle(p, before);
  }
  const leads = before === null || !near(tempo, before) && found.worth > better * worth(before), same = near(tempo, p.rival);
  const jumps = before !== null && family.some(k => near(tempo, k * before));
  if (leads) p.rival = tempo;
  p.rivalry = leads && same && proof(p, found.tempo) > needed ? p.rivalry + look : 0;
  if (p.rivalry >= (before !== null ? jumps ? 2 * wait : wait : found.clear ? 0.5 : 2.5)) {
    settle(p, tempo);
    if (before === null) p.trust = 1;
  }
  p.proof = proof(p, p.tempo ?? found.tempo);
  if (p.tempo === null) return;
  p.trust = min(patience, p.trust + (p.proof > kept && p.recent > 0.05 * p.sum ? look : -look));
  if (p.trust <= 0) p.tempo = null;
}

function steer(p: Draft, step: number) {
  if (p.tempo === null || p.recent < 0.05) return;
  const { at, top } = peak(-0.25, 0.25, 32, where => shape(p.fold, own, where) * (1 - (4 * where) ** 2)), off = at * clamp(2 * top / p.recent);
  p.beats -= 2.2 * off * step;
  p.tempo = clamp(p.tempo - 72 * off * step, slowest, fastest);
  p.pace += (p.tempo - p.pace) * step / 1.5;
  own.forEach((i, k) => spin(p.fold, i, -2 * PI * (k + 1) * 2.2 * off * step));
}

export function listen(before: Pulse | null | undefined, sound: Sound, wish: number | null): Pulse {
  const { rate } = sound, count = sound.samples.length / 2, span = round(rate / 100), step = span / rate;
  const heard = past(before?.heard, sound, size + count), p: Draft = { ...before ?? start(heard), heard };
  if (before && before.heard.rate !== rate) Object.assign(p, { rest: 0, levels: null });
  let at = span - p.rest;
  if (at <= count || p.tempo !== null && told(p.tempo, wish) !== p.tempo) Object.assign(p, { bank: p.bank.slice(), fold: p.fold.slice() });
  if (p.tempo !== null && told(p.tempo, wish) !== p.tempo) settle(p, told(p.tempo, wish));
  for (; at <= count; at += span) {
    const now = levels({ rate, samples: heard.samples.subarray(2 * at, 2 * (at + size)) }, edges), hit = p.levels ? onset(p.levels, now) : 0;
    p.levels = now;
    p.mean += (hit - p.mean) * step / 1.5;
    gather(p, hit - p.mean, step);
    steer(p, step);
    if (floor(p.time / look) !== floor((p.time - step) / look)) judge(p, wish);
  }
  p.rest = count - (at - span);
  return p;
}

export function beatsOf({ tempo, beats, rest, heard: { rate } }: Pulse) {
  return tempo === null ? null : beats + (rest / rate + late) * tempo / 60;
}
export const sureness = ({ tempo, proof, trust }: Pulse) => tempo === null ? min(0.2, proof / 5 / needed) : min(1, 0.25 + proof / 100, trust / 3);
