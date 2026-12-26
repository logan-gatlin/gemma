import type { Numbers, Size, Vector2 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";

const { atan2, ceil, cos, exp, floor, max, min, PI, sin } = Math;
const near = 0.3, { plus } = vectors;
export interface Spot { readonly x: number; readonly y: number; readonly size: number; readonly turn?: number }
type Values = Float32Array | Uint16Array;
interface Edges { readonly left: number; readonly right: number; readonly top: number; readonly bottom: number }

export const wrap = (angle: number) => angle - 2 * PI * floor((angle + PI) / (2 * PI));
export const whole = ({ width, height }: Size) => ({ x: width / 2, y: height / 2, size: max(width, height) });
export const upright = ([x, y]: Numbers, [u, v]: Numbers) => wrap(PI / 2 - atan2(y - v, u - x));

export function inside({ x, y, size, turn = 0 }: Spot, [u, v]: Numbers): Vector2 {
  const c = size * cos(turn), s = size * sin(turn), a = u - 0.5, b = v - 0.5;
  return [x + a * c - b * s, y + a * s + b * c];
}

export function grown([left, top]: Numbers, [right, bottom]: Numbers, turn: number, grow: number, lift: number) {
  const c = cos(turn), s = sin(turn), x = (left + right) / 2, y = (top + bottom) / 2, up = lift * (bottom - top);
  return { x: x - up * s, y: y + up * c, size: grow * max(right - left, bottom - top), turn };
}

export function around(points: readonly Numbers[], turn: number, grow: number, lift: number) {
  const c = cos(turn), s = sin(turn), across = points.map(([x, y]) => x * c + y * s), down = points.map(([x, y]) => y * c - x * s);
  const low: Vector2 = [min(...across), min(...down)], high: Vector2 = [max(...across), max(...down)], x = (low[0] + high[0]) / 2, y = (low[1] + high[1]) / 2;
  const back = [x * c - y * s - x, x * s + y * c - y];
  return grown(plus(low, back), plus(high, back), turn, grow, lift);
}

export function anchors(pixels: number, strides: Numbers) {
  return strides.flatMap((stride, i) => {
    if (stride === strides[i - 1]) return [];
    const cells = ceil(pixels / stride), each = 2 * strides.filter(other => other === stride).length;
    return Array.from({ length: cells * cells * each }, (_, n) => [(floor(n / each) % cells + 0.5) / cells, (floor(n / each / cells) + 0.5) / cells]);
  });
}

function overlap(a: Edges, b: Edges) {
  const width = min(a.right, b.right) - max(a.left, b.left), height = min(a.bottom, b.bottom) - max(a.top, b.top), area = ({ left, right, top, bottom }: Edges) => (right - left) * (bottom - top);
  return width > 0 && height > 0 ? width * height / (area(a) + area(b) - width * height) : 0;
}

export function found([boxes, scores]: readonly Values[], grid: readonly Numbers[], pixels: number, box: Spot) {
  const wide = boxes.length / grid.length, all = grid.flatMap(([x, y], i) => {
    const score = 1 / (1 + exp(-scores[i])), own = boxes.subarray(i * wide, (i + 1) * wide);
    if (!(score >= 0.5)) return [];
    const at = (k: number) => [own[k] / pixels + x, own[k + 1] / pixels + y], [u, v] = at(0), [w, h] = [own[2] / pixels / 2, own[3] / pixels / 2];
    return { score, places: [[u - w, v - h], [u + w, v + h], ...Array.from({ length: wide / 2 - 2 }, (_, k) => at(4 + 2 * k))].map(place => inside(box, place)) };
  }).map(({ score, places }) => ({ score, places, left: places[0][0], top: places[0][1], right: places[1][0], bottom: places[1][1] })).sort((a, b) => b.score - a.score);
  const kept: Vector2[][] = [];
  while (all.length) {
    const [best] = all, group = all.filter(other => other === best || overlap(best, other) > near), sum = group.reduce((sum, { score }) => sum + score, 0);
    all.splice(0, all.length, ...all.filter(other => !group.includes(other)));
    const mean = (k: number, axis: 0 | 1) => group.reduce((total, { score, places }) => total + score * places[k][axis], 0) / sum;
    kept.push(best.places.map((_, k) => [mean(k, 0), mean(k, 1)]));
  }
  return kept;
}
