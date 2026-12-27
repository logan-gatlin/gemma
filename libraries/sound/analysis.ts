import type { Pen } from "@gemma/ui";
import type { Sound } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";

const { PI, cos, floor, log10, max, min, sin, sqrt } = Math;
const size = 4096, half = size / 2, quarter = size / 4, rise = 3584;

const shape = Float64Array.from({ length: size }, (_, i) =>
  (i < rise ? sin(PI * (i + 0.5) / rise / 2) : cos(PI * (i + 0.5 - rise) / (size - rise) / 2)) ** 2);
const share = 1 / (size * shape.reduce((sum, n) => sum + n * n, 0));
const across = Float64Array.from({ length: size }, (_, i) => cos(2 * PI * i / size));
const down = Float64Array.from({ length: size }, (_, i) => -sin(2 * PI * i / size));
const places = Uint16Array.from({ length: size }, (_, i) => {
  let place = 0;
  for (let left = i, k = 1; k < size; k *= 4, left >>= 2) place = 4 * place + (left & 3);
  return place;
});
const re = new Float64Array(size), im = new Float64Array(size);

function transform() {
  for (let span = 1, step = quarter; span < size; span *= 4, step /= 4) {
    for (let k = 0; k < span; k++) {
      const c1 = across[k * step], s1 = down[k * step], c2 = across[2 * k * step], s2 = down[2 * k * step], c3 = across[3 * k * step], s3 = down[3 * k * step];
      for (let a = k; a < size; a += 4 * span) {
        const b = a + span, c = b + span, d = c + span, ar = re[a], ai = im[a];
        const br = re[b] * c1 - im[b] * s1, bi = re[b] * s1 + im[b] * c1;
        const cr = re[c] * c2 - im[c] * s2, ci = re[c] * s2 + im[c] * c2;
        const dr = re[d] * c3 - im[d] * s3, di = re[d] * s3 + im[d] * c3;
        const er = ar + cr, ei = ai + ci, fr = ar - cr, fi = ai - ci, gr = br + dr, gi = bi + di, hr = br - dr, hi = bi - di;
        re[a] = er + gr; im[a] = ei + gi;
        re[b] = fr + hi; im[b] = fi - hr;
        re[c] = er - gr; im[c] = ei - gi;
        re[d] = fr - hi; im[d] = fi + hr;
      }
    }
  }
}

const power = new Float64Array(half + 1), sums = new Float64Array(half + 1);
let analysed: WeakRef<Sound> | undefined;

function analyse(heard: Sound) {
  if (analysed?.deref() === heard) return;
  const { samples } = heard, from = samples.length - 2 * size;
  for (let i = 0; i < size; i++) {
    const place = places[i], weight = shape[i];
    re[place] = samples[from + 2 * i] * weight;
    im[place] = samples[from + 2 * i + 1] * weight;
  }
  transform();
  for (let k = 0; k <= half; k++) {
    const twin = (size - k) % size;
    power[k] = share * (re[k] ** 2 + im[k] ** 2 + (k === twin ? 0 : re[twin] ** 2 + im[twin] ** 2));
    if (k) sums[k] = sums[k - 1] + (power[k - 1] + power[k]) / 2;
  }
  analysed = new WeakRef(heard);
}

export const lowest = 20, highest = 20000;
export const pitch = (part: number) => lowest * (highest / lowest) ** part;
export const place = (hz: number) => Math.log(hz / lowest) / Math.log(highest / lowest);
export const scale = (count: number) => Array.from({ length: count + 1 }, (_, i) => pitch(i / count));

export const loudness = (strength: number) => strength > 0 ? clamp(1 + 20 * log10(strength) / 60) : 0;

export function levels(heard: Sound, edges: readonly number[]) {
  if (!heard.rate) return edges.slice(1).fill(0);
  analyse(heard);
  const until = edges.map(hz => {
    const at = max(0, min(half, hz * size / heard.rate)), k = min(half - 1, floor(at)), t = at - k;
    return sums[k] + t * (power[k] + t / 2 * (power[k + 1] - power[k]));
  });
  return edges.slice(1).map((_, i) => loudness(sqrt(max(0, until[i + 1] - until[i]))));
}

export function axis(p: Pen, x: number, foot: number, width: number) {
  p.path([[x, foot], [x + width, foot]], { stroke: "faint" });
  for (const [hz, name] of [[100, "100"], [1000, "1k"], [10000, "10k"]] as const) {
    const at = x + width * place(hz);
    p.path([[at, foot], [at, foot + 3]], { stroke: "quiet" });
    p.show(name, at, foot + 12, undefined, undefined, { size: 11, color: "quiet" });
  }
}
