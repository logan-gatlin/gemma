import { MeshoptSimplifier } from "meshoptimizer/simplifier";

const { floor, hypot, max } = Math, most = 60_000, least = 60, unseen = 0.3, safety = 2, bend = 0.3, change = 0.5, finished = new WeakSet();
let ready = false;
MeshoptSimplifier.ready.then(() => { ready = true; });

export const longestOf = ({ x, y, z }) => max(hypot(...x), hypot(...y), z ? hypot(...z) : 1);

function looksOf({ position, ...rest }) {
  const total = position.length / 3, lists = Object.entries(rest).filter(([, data]) => data).map(([name, data]) => ({ data, wide: data.length / total, weight: name === "normal" ? bend : change }));
  const wide = lists.reduce((sum, list) => sum + list.wide, 0), looks = new Float32Array(wide * total);
  let from = 0;
  for (const { data, wide: own } of lists) {
    for (let i = 0; i < total; i++) for (let k = 0; k < own; k++) looks[wide * i + from + k] = data[own * i + k];
    from += own;
  }
  return [looks, wide, lists.flatMap(({ wide, weight }) => Array(wide).fill(weight))];
}

function coarser(columns, { index, count, error }) {
  const { position } = columns, [found, off] = MeshoptSimplifier.simplifyWithAttributes(index, position, 3, ...looksOf(columns), null, 3 * floor(count / 6), 1, []);
  if (found.length > 0.8 * count || found.length < 3) return null;
  const own = new Uint32Array(new SharedArrayBuffer(4 * found.length));
  own.set(found);
  return { index: own, count: own.length, error: error + safety * off * MeshoptSimplifier.getScale(position, 3) };
}

export function levelFor({ levels, columns, longest }, point) {
  const last = levels.at(-1), allowed = unseen * point / longest;
  if (ready && !finished.has(levels) && allowed > 2 * last.error && last.count > least && levels[0].count <= most) {
    const next = coarser(columns, last);
    if (next) levels.push(next); else finished.add(levels);
  }
  return levels.findLastIndex(({ error }) => error <= allowed);
}
