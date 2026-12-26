import { advance, alike, drop, unborn } from "./bodies-steps.js";
import { asleep, wide } from "./bodies.js";

const { floor, max, min } = Math, { card, equalValues } = globalThis[Symbol.for("gemma.media")];
const slice = 8, most = 4, roomy = 2 ** 22, part = 7, fine = 32767, turn = 1 / 8192;
const runs = new WeakMap();
let serial = 0;

const still = (body, count) => {
  for (let i = 0; i < count; i++) if (!body[wide * i + asleep]) return false;
  return true;
};
const isDone = (run, steps) => run.rests || run.step > steps;

function step(run) {
  const { list, walls, rows, settings } = run, { body, state } = advance(run.state, list, walls, rows, settings), count = list.count, pose = new Float32Array(part * count);
  for (let i = 0; i < count; i++) pose.set(body.subarray(wide * i, wide * i + part), part * i);
  if (run.step % run.every === 0) run.poses.push(pose);
  if (run.poses.length * pose.length > roomy) run.poses = run.poses.filter((_, i) => i % 2 === 0), run.every *= 2;
  Object.assign(run, { state, last: pose, rests: still(body, count), step: run.step + 1 });
}

export const runOf = fall => runs.get(fall);
export function worked(list, walls, rows, settings, steps, falls = []) {
  const known = falls.filter(fall => runs.has(fall)), isIt = run => alike(run.list.asked, list.asked) && alike(run.walls.asked, walls.asked) && equalValues(run.settings, settings);
  const old = known.find(fall => isIt(runOf(fall))), fall = old ?? Object.freeze({ fall: ++serial }), others = known.filter(other => other !== fall);
  if (!old) runs.set(fall, { list, walls, rows, settings, every: 1, state: unborn, poses: [], last: null, step: 0, rests: false, whole: false });
  for (const other of others) drop(runOf(other).state.world);
  const run = runOf(fall), start = card.wall(), first = run.step;
  while (!isDone(run, steps)) {
    try {
      step(run);
    } catch (error) {
      if (error?.passing !== "late" || run.step === first) throw error;
      break;
    }
    if (card.wall() - start > slice && card.goOn(true)) break;
  }
  const share = isDone(run, steps) ? 1 : run.step / (steps + 1);
  if (share === 1) drop(run.state.world), run.whole = true;
  return { run, fresh: !old, share, falls: [fall, ...others.filter(other => runOf(other).whole)].slice(0, most) };
}

export function posesAt({ poses, last, step, every }, count, at) {
  const i = min(floor(at / every), poses.length - 1), from = i * every, to = min(from + every, step - 1), t = to > from ? min(1, (at - from) / (to - from)) : 0;
  const a = poses[i], b = poses[i + 1] ?? last, body = new Float32Array(wide * count);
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

export function write(run) {
  const { step, every } = run, poses = [...run.poses, run.last], wide = run.last.length, count = poses.length, high = 20 + 4 * wide, low = high + wide * count;
  const bytes = new Uint8Array(low + wide * count), least = new Float32Array(bytes.buffer, 20, wide), signs = new Float32Array(wide / part).fill(1);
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
  const grain = max(...spans.map(([a, b], c) => c % part < 3 ? b - a : 0)) / fine || 1;
  new Uint32Array(bytes.buffer, 0, 4).set([wide / part, count, every, step]);
  new Float32Array(bytes.buffer, 16, 1).set([grain]);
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
  const [bodies, count, every, step] = new Uint32Array(bytes.buffer, bytes.byteOffset, 4), wide = part * bodies, [grain, ...least] = new Float32Array(bytes.buffer, bytes.byteOffset + 16, 1 + wide);
  const poses = Array.from({ length: count }, () => new Float32Array(wide)), high = 20 + 4 * wide, low = high + wide * count;
  for (let c = 0; c < wide; c++) {
    const by = c % part < 3 ? grain : turn;
    let one = 0, two = 0;
    poses.forEach((pose, f) => {
      const told = bytes[high + c * count + f] << 8 | bytes[low + c * count + f], now = (told >> 1 ^ -(told & 1)) + (f < 2 ? one : 2 * one - two) & 0xffff;
      pose[c] = least[c] + now * by;
      [one, two] = [now, one];
    });
  }
  read.set(bytes, { last: poses.pop(), poses, every, step, count: bodies });
  return read.get(bytes);
}
