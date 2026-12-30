import { gp, type Format, type Picture, type Vector2, type Vector3, all, type Points, type Pixels } from "@gemma/core";
import { field, knob, plate, row } from "@gemma/ui";
import { guide, preview } from "./ring.ts";
import { keysOf, light, number, points, texture, vector, vectors } from "@gemma/core/internal.ts";
import { compute, fromRecord, kindOf, order } from "./pass.ts";
import { columnOf } from "./internal.ts";
import { foresee } from "./foresee.ts";

type Look = ReturnType<typeof look>;
interface Found { readonly position: Vector2; readonly size: number }
interface Known extends Found { readonly id: number; readonly at: number; readonly speed: Vector2 }
interface Seen { readonly picture: Picture; readonly size: Vector2 }


const finest = 320, drawings = { r32f: ["r32float", "c.r"], rg32f: ["rg32float", "length(c.xy)"], rgba16f: ["rgba16float", "paintedOf(c)"] } as const;
const code = (drawing: keyof typeof drawings) => `@group(0) @binding(0) var cells: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var small: texture_storage_2d<${drawings[drawing][0]}, write>;
@group(0) @binding(2) var picture: texture_2d<f32>;
${light.wgsl}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(cells))) { return; }
  let size = textureDimensions(picture);
  let ratio = (max(size.x, size.y) + ${finest - 1}u) / ${finest}u;
  let skip = max(1u, ratio >> 3u);
  let share = f32(skip * skip) / f32(ratio * ratio);
  let end = min((id.xy + 1u) * ratio, size);
  var lit = 0.0;
  var sum = vec4f(0);
  var count = 0.0;
  for (var y = id.y * ratio; y < end.y; y += skip) {
    for (var x = id.x * ratio; x < end.x; x += skip) {
      let c = textureLoad(picture, vec2u(x, y), 0);
      sum += c;
      count += 1.0;
      if (${drawings[drawing][1]} >= 0.5) { lit += share; }
    }
  }
  textureStore(cells, id.xy, vec4f(lit));
  textureStore(small, id.xy, sum / count);
}`;

const { ceil, hypot, max, PI, sqrt } = Math, { minus, plus, times } = vectors;
const least = 0.125, most = 200, late = 2, memory = 0.25, patient = 0.8, near = 1e-9;
const blob = { position: vector(2), size: number(), id: number() };

function look(image: Picture, at: number) {
  const { width, height } = image, format = kindOf(image), ratio = ceil(max(width, height) / finest);
  const drawing = format === "r8" ? "r32f" : format === "rg32f" || format === "r32f" ? format : "rgba16f", shown: Format = drawing === "rgba16f" ? "rgba8" : drawing;
  const { cells, small } = compute({ width: ceil(width / ratio), height: ceil(height / ratio), images: [image],
    code: code(drawing), targets: { cells: "r32f", small: drawing } });
  order(cells);
  order(small, shown);
  return { cells, small, shown, at, left: late, ratio, size: [width, height] as const };
}

function areas({ cells, ratio, size }: Look): Found[] {
  const { width, height, data } = cells, parents: number[] = [], sums: Vector3[] = [];
  const root = (i: number) => {
    while (parents[i] !== i) i = parents[i] = parents[parents[i]];
    return i;
  };
  let above: { readonly start: number; readonly end: number; readonly label: number }[] = [];
  for (let y = 0, i = 0; y < height; y++) {
    const row: typeof above = [];
    let next = 0;
    for (let x = 0; x < width; x++, i++) {
      if (data[i] < least) continue;
      const start = x, sum: [number, number, number] = [0, 0, 0];
      for (; x < width && data[i] >= least; x++, i++) sum[0] += data[i], sum[1] += data[i] * (x + 0.5), sum[2] += data[i] * (y + 0.5);
      let own = -1;
      while (next < above.length && above[next].end < start) next++;
      for (let k = next; k < above.length && above[k].start <= x; k++) {
        const other = root(above[k].label);
        if (own < 0) own = other;
        else if (other !== own) {
          parents[other] = own;
          sums[own] = plus(sums[own], sums[other]);
        }
      }
      if (own < 0) {
        own = parents.length;
        parents.push(own);
        sums.push(sum);
      } else sums[own] = plus(sums[own], sum);
      row.push({ start, end: x, label: own });
      if (x === width) break;
    }
    i = (y + 1) * width;
    above = row;
  }
  return sums.flatMap(([area, x, y], i) => parents[i] !== i ? [] : {
    position: [x / area * ratio - size[0] / 2, size[1] / 2 - y / area * ratio], size: 2 * ratio * sqrt(area / PI),
  });
}

function follow(found: readonly Found[], known: readonly Known[], smallest: number, reach: number, at: number): Known[] {
  const pairs = found.flatMap((now, i) => known.flatMap((old, k) => {
    const far = hypot(...minus(minus(now.position, old.position), times(old.speed, at - old.at)));
    return far < reach + (now.size + old.size) / 2 ? { far, i, k } : [];
  })).sort((a, b) => a.far - b.far);
  const names = new Map<number, Known>(), kept = new Set<number>();
  for (const { i, k } of pairs) if (!names.has(i) && !kept.has(k)) {
    names.set(i, known[k]);
    kept.add(k);
  }
  const lost = known.filter((old, k) => !kept.has(k) && at - old.at < memory - near), taken = new Set([...names.values(), ...lost].map(({ id }) => id));
  let id = 1;
  return [...lost, ...found.flatMap((now, i): Known | [] => {
    const old = names.get(i);
    if (old) {
      const [x, y] = minus(now.position, old.position), since = at - old.at;
      return { ...now, id: old.id, at, speed: [x / since, y / since] };
    }
    if (now.size < smallest) return [];
    while (taken.has(id)) id++;
    taken.add(id);
    return { ...now, id, at, speed: [0, 0] };
  })];
}

const listed = (blobs: readonly Known[]) => fromRecord(points(blob), { length: blobs.length,
  position: blobs.flatMap(({ position }) => position), size: blobs.map(({ size }) => size), id: blobs.map(({ id }) => id),
});

class Tracker {
  image?: Picture;
  smallest?: number;
  looks: Look[] = [];
  known: Known[] = [];
  seen?: Seen;
  blobs = listed([]);

  track(image: Picture, smallest: number, now: number) {
    for (const turn of this.looks) turn.left--;
    if (image !== this.image || smallest !== this.smallest) {
      this.looks.push(look(image, now));
      this.image = image;
      this.smallest = smallest;
    }
    if (this.looks[0]?.left === 0) {
      const first = this.looks.shift()!;
      const found = areas(first).filter(({ size }) => size >= patient * smallest).sort((a, b) => b.size - a.size).slice(0, most);
      this.seen = { picture: fromRecord(texture(), { width: first.small.width, height: first.small.height, data: () => columnOf(first.small, first.shown) }), size: first.size };
      this.known = follow(found, this.known, smallest, 0.03 * max(...first.size), first.at).sort((a, b) => a.id - b.id);
      this.blobs = listed(this.known.filter(({ at }) => at === first.at));
    }
    return this.blobs;
  }
}

type Row = {
  /** The picture to search for bright areas. */
  image: Picture | null;
  /** How wide an area must be to count, in pixels. */
  smallest: Pixels<0> | null;
};

type Result = {
  /** Use Pick to read position, size or id for each area. */
  blobs: Points<{ position: Vector2; size: number; id: number }> | null;
};

export default class FindBlobs {
  static meta = {
    name: "Find Blobs",
    description: "Find the bright areas of a picture and follow each one under its own number",
    tags: ["track", "blob track", "blob tracking", "people counting", "count", "contour", "detect", "centroid", "camera", "tracking", "interactive", "areas", "spots", "object detection", "people"],
    accent: "#ffd166",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
      <circle cx="6" cy="6.5" r="4.2"/><circle cx="6" cy="6.5" r="1.7" fill="currentColor" stroke="none"/><circle cx="13" cy="13" r="2.9"/><circle cx="13" cy="13" r="1.1" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  smallest: Pixels<0> = 20;
  private trackers: (Tracker | undefined)[] = [];

  execute(given: readonly Row[]): Result[] {
    foresee(() => keysOf(drawings).map(code));
    this.trackers.length = given.length;
    const now = performance.now() / 1000;
    return given.map(({ image, smallest }, i) => {
      if (!image || smallest === null) {
        this.trackers[i] = undefined;
        return { blobs: null };
      }
      const before = this.trackers[i]?.image;
      if (before?.width !== image.width || before.height !== image.height) this.trackers[i] = new Tracker();
      return { blobs: this.trackers[i]!.track(image, smallest, now) };
    });
  }

  display({ image }: Row) {
    const { index } = all<FindBlobs>(), { blobs, seen } = this.trackers[index] ?? {};
    const panel = preview(image && seen?.picture, (p, { box: [left, top], scale }) => {
      if (!seen || !blobs) return;
      const [width, height] = seen.size, step = scale / ceil(max(width, height) / finest), { position, size, id } = blobs;
      const dot = blobs.length > 30 ? 3 : 0, tags: Vector3[] = [];
      const rings = Array.from(size, (d, i) => {
        const x = left + (position[2 * i] + width / 2) * step, y = top + (height / 2 - position[2 * i + 1]) * step, r = d * step / 2;
        if (r < dot) p.circle(x, y, 1.6, "hand");
        else guide(p, gp.oval([x, y], r + 2), false);
        return { x, y, r, label: String(id[i]) };
      });
      for (const { x, y, r, label } of rings.sort((a, b) => b.r - a.r).slice(0, 30)) {
        if (r < dot) break;
        const w = 9 + 7 * label.length, [cx, cy] = gp.within([x + 0.7 * r + w / 2, y - 0.7 * r - 9], { width: 266, height: 154 }, w / 2 + 5);
        if (tags.some(([u, v, span]) => Math.abs(u - cx) < (span + w) / 2 + 1 && Math.abs(v - cy) < 17)) continue;
        tags.push([cx, cy, w]);
        p.show(label, cx - w / 2, cy - 8, w, 16, { fill: "hand", color: "#101c20", radius: 8, size: 12 });
      }
    }).ports({ input: "image", output: "blobs" });
    return plate(panel, row(knob("smallest"), field("smallest", { step: 1 }).size(212, 43).fontSize(19)));
  }
}
