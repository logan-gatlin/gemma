import { advance, alike, drop, unborn } from "./bodies-steps.js";
import { asleep, wide } from "./bodies.js";

const { ceil, floor, max, min } = Math, { card, equalValues } = globalThis[Symbol.for("gemma.media")];
const slice = 8, most = 16, roomy = 2 ** 22, part = 7, fine = 32767, turn = 1 / 8192;
const runs = new Map();
let serial = 0;

const still = (body, count) => {
  for (let i = 0; i < count; i++) if (!body[wide * i + asleep]) return false;
  return true;
};
const isDone = (run, steps) => run.rests || run.step > steps;

function step(run) {
  const { list, walls, rows, settings, every } = run, { body, state } = advance(run.state, list, walls, rows, settings), count = list.count;
  run.rests = still(body, count);
  if (run.step % every === 0 || run.rests) {
    const pose = new Float32Array(part * count);
    for (let i = 0; i < count; i++) pose.set(body.subarray(wide * i, wide * i + part), part * i);
    run.poses.push(pose);
  }
  run.state = state;
  run.step++;
}

export function worked(list, walls, rows, settings, steps) {
  let run = runs.values().find(old => alike(old.list.asked, list.asked) && alike(old.walls.asked, walls.asked) && equalValues(old.settings, settings));
  const fresh = !run;
  run ??= { id: ++serial, list, walls, rows, settings, every: ceil(part * list.count * steps / roomy) || 1, state: unborn, poses: [], step: 0, rests: false };
  runs.delete(run.id);
  runs.set(run.id, run);
  const [oldest] = runs.values();
  if (runs.size > most) drop(oldest.state.world), runs.delete(oldest.id);
  const start = card.wall(), first = run.step;
  while (!isDone(run, steps)) {
    try {
      step(run);
    } catch (error) {
      if (error?.passing !== "late" || run.step === first) throw error;
      break;
    }
    if (card.wall() - start > slice && card.goOn(true)) break;
  }
  const share = isDone(run, steps) ? 1 : run.step / steps;
  if (share === 1) drop(run.state.world);
  return { run, fresh, share };
}
export const runOf = id => runs.get(id);

export function posesAt({ poses }, count, at) {
  const last = poses.length - 1, i = min(floor(at), last), t = min(at, last) - i, a = poses[i], b = poses[min(i + 1, last)], body = new Float32Array(wide * count);
  for (let n = 0; n < count; n++) {
    const from = part * n, to = wide * n;
    for (let k = 0; k < 3; k++) body[to + k] = a[from + k] + (b[from + k] - a[from + k]) * t;
    let dot = 0, long = 0;
    for (let k = 3; k < part; k++) dot += a[from + k] * b[from + k];
    for (let k = 3; k < part; k++) {
      const turn = a[from + k] * (1 - t) + b[from + k] * (dot < 0 ? -t : t);
      long += turn * turn;
      body[to + k] = turn;
    }
    long = Math.sqrt(long) || 1;
    for (let k = 3; k < part; k++) body[to + k] /= long;
  }
  return body;
}

export function write({ poses, every }) {
  const wide = poses[0].length, count = poses.length, bytes = new Uint8Array(16 + 4 * wide + 2 * wide * count), least = new Float32Array(bytes.buffer, 16, wide), signs = new Float32Array(wide / part).fill(1);
  const rows = poses.map((pose, f) => pose.map((n, c) => {
    const body = floor(c / part);
    if (c % part === 3 && f) {
      let dot = 0;
      for (let k = 0; k < 4; k++) dot += pose[c + k] * poses[f - 1][c + k];
      if (dot < 0) signs[body] = -signs[body];
    }
    return Number.isFinite(n) ? c % part < 3 ? n : signs[body] * n : 0;
  }));
  const spans = Array.from(least, (_, c) => rows.reduce(([a, b], row) => [min(a, row[c]), max(b, row[c])], [Infinity, -Infinity]));
  const grain = max(...spans.map(([a, b], c) => c % part < 3 ? b - a : 0)) / fine || 1, high = 16 + 4 * wide, low = high + wide * count;
  new Uint32Array(bytes.buffer, 0, 3).set([wide / part, count, every]);
  new Float32Array(bytes.buffer, 12, 1).set([grain]);
  for (let c = 0; c < wide; c++) {
    const by = c % part < 3 ? grain : turn;
    least[c] = spans[c][0];
    let one = 0, two = 0;
    rows.forEach((row, f) => {
      const now = Math.round((row[c] - least[c]) / by), step = now - (f < 2 ? one : 2 * one - two) << 16 >> 16, told = (step << 1 ^ step >> 15) & 0xffff;
      bytes[high + c * count + f] = told >> 8;
      bytes[low + c * count + f] = told & 255;
      [one, two] = [now, one];
    });
  }
  return bytes;
}

const read = new WeakMap();
export function recalled(bytes) {
  if (read.has(bytes)) return read.get(bytes);
  const [bodies, count, every] = new Uint32Array(bytes.buffer, bytes.byteOffset, 3), wide = part * bodies, [grain, ...least] = new Float32Array(bytes.buffer, bytes.byteOffset + 12, 1 + wide);
  const poses = Array.from({ length: count }, () => new Float32Array(wide)), high = 16 + 4 * wide, low = high + wide * count;
  for (let c = 0; c < wide; c++) {
    const by = c % part < 3 ? grain : turn;
    let one = 0, two = 0;
    poses.forEach((pose, f) => {
      const told = bytes[high + c * count + f] << 8 | bytes[low + c * count + f], now = (told >> 1 ^ -(told & 1)) + (f < 2 ? one : 2 * one - two) & 0xffff;
      pose[c] = least[c] + now * by;
      [one, two] = [now, one];
    });
  }
  read.set(bytes, { poses, every, count: bodies });
  return read.get(bytes);
}
