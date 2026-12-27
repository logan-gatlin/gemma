import { insets } from "../site/shapes.js";
import { at } from "./kinds.js";

const area = ring => ring.reduce((sum, [x, y], i) => { const [a, b] = ring[(i + 1) % ring.length]; return sum + x * b - a * y; }, 0) / 2;
const cross = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
const holds = (a, b, c, p) => cross(a, b, p) >= 0 && cross(b, c, p) >= 0 && cross(c, a, p) >= 0;
function ears([first, ...holes]) {
  let outer = first;
  for (const hole of holes) {
    const h = hole.reduce((best, [x], i) => x > hole[best][0] ? i : best, 0), p = hole[h];
    const free = (a, b) => [outer, hole].every(ring => ring.every((c, i) => {
      const d = ring[(i + 1) % ring.length];
      if ([a, b].some(end => end === c || end === d)) return true;
      return cross(a, b, c) * cross(a, b, d) > 0 || cross(c, d, a) * cross(c, d, b) > 0;
    }));
    const o = outer.map((q, i) => [Math.hypot(q[0] - p[0], q[1] - p[1]), i]).sort(([a], [b]) => a - b).find(([, i]) => free(outer[i], p))[1];
    outer = [...outer.slice(0, o + 1), ...hole.slice(h), ...hole.slice(0, h + 1), ...outer.slice(o)];
  }
  const left = [...outer], made = [];
  while (left.length > 3) {
    let best = -1, most = -1;
    for (let i = 0; i < left.length; i++) {
      const a = left.at(i - 1), b = left[i], c = left[(i + 1) % left.length], size = cross(a, b, c);
      if (size <= 1e-9 || left.some(p => p !== a && p !== b && p !== c && !(p[0] === a[0] && p[1] === a[1]) && !(p[0] === c[0] && p[1] === c[1]) && holds(a, b, c, p))) continue;
      const round = size / (Math.hypot(a[0] - b[0], a[1] - b[1]) + Math.hypot(b[0] - c[0], b[1] - c[1]) + Math.hypot(a[0] - c[0], a[1] - c[1])) ** 2;
      if (round > most) { most = round; best = i; }
    }
    if (best < 0) best = left.findIndex((b, i) => Math.abs(cross(left.at(i - 1), b, left[(i + 1) % left.length])) <= 1e-9);
    if (best < 0) throw new Error("A letter cannot be cut");
    const cut = [left.at(best - 1), left[best], left[(best + 1) % left.length]];
    if (cross(...cut) > 1e-9) made.push(cut);
    left.splice(best, 1);
  }
  return [...made, left];
}
export function shaped(raw, bevel) {
  const rings = raw.toSorted((a, b) => Math.abs(area(b)) - Math.abs(area(a))).map((ring, i) => (area(ring) > 0) === !i ? ring : ring.toReversed());
  if (!bevel) return { rings, cuts: ears(rings) };
  const outer = rings.flat(), inner = rings.map(ring => insets(ring, bevel)), all = inner.flat(), same = (a, b) => a[0] === b[0] && a[1] === b[1];
  return { rings, cuts: ears(inner.map(ring => ring.filter((p, i) => !same(p, ring.at(i - 1))))).map(cut => cut.map(point => outer[all.indexOf(point)])) };
}
const inside = ([x, y], ring) => ring.reduce((odd, [a, b], i) => { const [c, d] = ring[(i + 1) % ring.length]; return b > y !== d > y && x < (c - a) * (y - b) / (d - b) + a ? !odd : odd; }, false);
function islands(rings) {
  const firsts = rings.filter(ring => !rings.some(other => other !== ring && inside(ring[0], other)));
  return firsts.map(first => [first, ...rings.filter(ring => ring !== first && inside(ring[0], first))]);
}
function thinned(ring, slack) {
  const kept = [ring[0]];
  let from = 0;
  for (let i = 2; i <= ring.length; i++) {
    const a = ring[from], b = ring[i % ring.length], far = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (ring.slice(from + 1, i).every(p => Math.abs(cross(a, b, p)) <= slack * far)) continue;
    kept.push(ring[from = i - 1]);
  }
  return kept;
}
export function written(word, size, base = 0, { font = "noto-bold", weight, slack = 0, bevel } = {}) {
  const { width, letters } = JSON.parse(Bun.spawnSync(["python3", at("website/make/letters.py"), at(`website/site/fonts/${font}.woff2`), word, String(size), ...weight ? [String(weight)] : []]).stdout.toString());
  return { width, letters: letters.flatMap(rings => islands(rings.map(ring => (slack ? thinned(ring, slack) : ring).map(([x, y]) => [x - width / 2, y + base]))).map(rings => shaped(rings, bevel))) };
}
export const plain = ({ rings, cuts }) => { const all = rings.flat(); return { rings: rings.map(ring => ring.flatMap(point => point.map(value => +value.toFixed(3)))), cuts: cuts.flatMap(cut => cut.map(point => all.indexOf(point))) }; };
