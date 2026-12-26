import { MeshoptSimplifier } from "meshoptimizer/simplifier";
import { welded } from "./weld.js";

const { floor } = Math, least = 60, safety = 2, bend = 0.3, change = 0.5;
export const ready = Promise.resolve(MeshoptSimplifier.ready);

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

export function* simpler(surface, most) {
  const whole = yield* welded(surface);
  if (!whole) return null;
  const { index, columns } = whole, levels = [{ index, count: surface.count, error: 0 }];
  if (surface.count > most || !MeshoptSimplifier.supported) return { columns, levels };
  const looks = looksOf(columns), scale = MeshoptSimplifier.getScale(columns.position, 3);
  for (let last = levels[0]; last.count > least; last = levels.at(-1)) {
    yield;
    const [found, off] = MeshoptSimplifier.simplifyWithAttributes(last.index, columns.position, 3, ...looks, null, 3 * floor(last.count / 6), 1, []);
    if (found.length > 0.8 * last.count || found.length < 3) break;
    const own = new Uint32Array(new SharedArrayBuffer(4 * found.length));
    own.set(found);
    levels.push({ index: own, count: own.length, error: last.error + safety * off * scale });
  }
  return { columns, levels };
}
