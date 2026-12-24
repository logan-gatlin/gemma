export const low = -0.5, high = 1.5;
export const gap = 0.001;
const ease = 0.42;

const shapes = ["hold", "linear", "bezier"];
const eases = {
  smooth: {},
  settle: { out: [1 / 3, 1], in: [-1 / 3, 0] },
  overshoot: { out: [1 / 3, 1.5], in: [-1 / 3, 0] },
};
export const forms = ["hold", "linear", ...Object.keys(eases)];
const shapeOf = key => key.shape ?? "bezier";
const clamp = (n, from, to) => Math.max(from, Math.min(to, n));
const tidy = n => Math.round(n * 1000) / 1000 || 0;

export function flaw(keys) {
  if (keys.length < 2) return "a curve needs two keys";
  for (const [i, { at, value, in: before, out, shape = "bezier" }] of keys.entries()) {
    if (!(at >= 0 && at <= 1)) return "keys lie between 0 and 1";
    if (i && !(at > keys[i - 1].at)) return "keys must be in order, each at its own time";
    if (!(value >= low && value <= high)) return `values lie between ${low} and ${high}`;
    if (!shapes.includes(shape)) return "a shape is one of " + shapes.join(", ");
    if (![before, out].every(arm => arm === undefined || (arm.length === 2 && arm.every(Number.isFinite))))
      return "an arm is a time and a value";
    if (before?.[0] > 0 || out?.[0] < 0) return "arms must not cross their key";
  }
}

export function active(keys, i, side) {
  const from = side === "in" ? i - 1 : i;
  return from >= 0 && from < keys.length - 1 && shapeOf(keys[from]) === "bezier";
}

function pair(keys, i) {
  const a = keys[i], b = keys[i + 1], length = b.at - a.at;
  const cut = ({ value }, [time, level]) => {
    const room = level < 0 ? value - low : high - value, share = level ? Math.min(1, room / Math.abs(level)) : 1;
    return [time * share, level * share];
  };
  const out = cut(a, a.out ?? [ease * length, 0]), into = cut(b, b.in ?? [-ease * length, 0]);
  const x = out[0] / length, y = -into[0] / length, reach = Math.max(1, x + y - Math.sqrt(x * y));
  return [out, into].map(([time, level]) => [time / reach, level / reach]);
}
export const arm = (keys, i, side) => side === "in" ? pair(keys, i - 1)[1] : pair(keys, i)[0];

export function points(keys, i) {
  const a = keys[i], b = keys[i + 1], [out, into] = pair(keys, i);
  return [[a.at, a.value], [a.at + out[0], a.value + out[1]], [b.at + into[0], b.value + into[1]], [b.at, b.value]];
}

const known = new WeakMap();
function bendsOf(keys) {
  if (!known.has(keys)) known.set(keys, keys.slice(1).map((_, i) => {
    const [a, b, c, d] = points(keys, i), length = d[0] - a[0];
    const x1 = 3 * (b[0] - a[0]) / length, x2 = 3 * (c[0] - b[0]) / length - x1;
    return { from: a[0], length, x1, x2, x3: 1 - x1 - x2, p: a[1], q: b[1], u: c[1], v: d[1] };
  }));
  return known.get(keys);
}

function solve({ from, length, x1, x2, x3 }, time) {
  const f = (time - from) / length;
  let low = 0, high = 1, s = f;
  for (let i = 0; i < 64; i++) {
    const miss = ((x3 * s + x2) * s + x1) * s - f, step = miss / ((3 * x3 * s + 2 * x2) * s + x1), next = s - step;
    if (miss === 0) break;
    if (Math.abs(step) < 1e-9) return next;
    if (miss > 0) high = s;
    else low = s;
    s = next > low && next < high ? next : (low + high) / 2;
  }
  return s;
}

export function sample(keys, time) {
  const first = keys[0], last = keys.at(-1);
  if (time <= first.at) return first.value;
  if (time >= last.at) return last.value;
  let i = 0;
  while (keys[i + 1].at <= time) i++;
  const a = keys[i], b = keys[i + 1], shape = shapeOf(a);
  if (time === a.at || shape === "hold") return a.value;
  if (shape === "linear") return a.value + (b.value - a.value) * ((time - a.at) / (b.at - a.at));
  const bend = bendsOf(keys)[i], s = solve(bend, time), r = 1 - s;
  return r * r * r * bend.p + 3 * r * r * s * bend.q + 3 * r * s * s * bend.u + s * s * s * bend.v;
}

function align(keys, i, side, aspect) {
  const key = keys[i], other = side === "in" ? "out" : "in";
  if (!active(keys, i, side)) return;
  const [time, value] = arm(keys, i, other), [x, y] = arm(keys, i, side);
  const reach = Math.hypot(time * aspect, value);
  if (!reach) return;
  const length = Math.hypot(x * aspect, y) / reach;
  key[side] = [-time * length || 0, -value * length || 0];
}

const copy = keys => keys.map(key => ({ ...key }));

export function move(keys, i, [time, value], { detent = 0 } = {}) {
  if (!time && !value) return keys;
  const next = copy(keys), key = next[i], [from, to] = span(keys, i);
  if (time) key.at = clamp(tidy(key.at + time), from, to);
  if (value) key.value = clamp(tidy(key.value + value), low, high);
  for (const stop of [0, 1]) if (value && Math.abs(key.value - stop) < detent) key.value = stop;
  return next;
}

export function span(keys, i) {
  const from = i ? tidy(keys[i - 1].at + gap) : 0;
  return [from, i < keys.length - 1 ? Math.max(from, tidy(keys[i + 1].at - gap)) : 1];
}

export function bend(keys, i, side, [time, value], { detent, aspect, least, linked, current }) {
  const other = side === "in" ? "out" : "in";
  const next = copy(keys), key = next[i], [x, y] = arm(keys, i, side), sign = side === "in" ? -1 : 1;
  if (!linked && current[i][other]) key[other] = current[i][other];
  if (!time && !value) return next;
  const length = Math.max(Math.abs(keys[i + sign].at - key.at), Math.abs(x));
  let ahead = clamp(sign * tidy(x + time), 0, length), level = clamp(tidy(y + value), low - key.value, high - key.value);
  if (Math.abs(level) < detent) level = 0;
  const reach = Math.hypot(ahead * aspect, level);
  if (reach < least) [ahead, level] = reach ? [ahead * least / reach, level * least / reach] : [least / aspect, 0];
  key[side] = [sign * ahead || 0, level];
  if (linked) align(next, i, other, aspect);
  return next;
}

export function insert(keys, time) {
  const next = copy(keys), value = clamp(sample(keys, time), low, high), last = keys.length - 1;
  if (keys.some(key => Math.abs(key.at - time) < gap)) return { keys, index: null };
  const before = keys.findIndex(key => key.at > time), index = before < 0 ? last + 1 : before;
  if (index === 0 || index > last) {
    const end = next[index ? last : 0], shape = shapeOf(keys[index ? last - 1 : 0]), side = index ? "out" : "in";
    const length = Math.abs(end.at - time) * ease;
    end[side] = [index ? length : -length, 0];
    if (index) end.shape = shape;
    next.splice(index, 0, { at: time, value, shape, [index ? "in" : "out"]: [index ? -length : length, 0] });
    return { keys: next, index };
  }
  const a = next[index - 1], b = next[index], shape = shapeOf(a), key = { at: time, value, shape };
  if (shape === "bezier") {
    const [p, q, u, v] = points(keys, index - 1), s = solve(bendsOf(keys)[index - 1], time);
    const mix = (m, n) => [m[0] + (n[0] - m[0]) * s, m[1] + (n[1] - m[1]) * s], way = (m, n) => [n[0] - m[0], n[1] - m[1]];
    const pq = mix(p, q), qu = mix(q, u), uv = mix(u, v), left = mix(pq, qu), right = mix(qu, uv), middle = [time, value];
    a.out = way(p, pq);
    key.in = way(middle, left);
    key.out = way(middle, right);
    b.in = way(v, uv);
  }
  next.splice(index, 0, key);
  return { keys: next, index };
}

export function remove(keys, i) {
  return keys.length <= 2 ? keys : keys.toSpliced(i, 1);
}

export function reshape(keys, i, form) {
  const next = copy(keys), a = next[i], b = next[i + 1], arms = eases[form], size = [b.at - a.at, b.value - a.value];
  a.shape = arms ? "bezier" : form;
  if (!arms) return next;
  for (const [key, side] of [[a, "out"], [b, "in"]]) {
    delete key[side];
    if (arms[side]) key[side] = arms[side].map((n, axis) => n * size[axis] || 0);
  }
  return next;
}

export function formOf(keys, i) {
  const { shape = "bezier", out } = keys[i], into = keys[i + 1].in;
  if (shape !== "bezier") return shape;
  const near = (a, b) => a?.every((n, axis) => Math.abs(n - b[axis]) < 1e-9);
  return ["settle", "overshoot"].find(form => {
    const set = reshape(keys, i, form);
    return near(out, set[i].out) && near(into, set[i + 1].in);
  }) ?? "smooth";
}
