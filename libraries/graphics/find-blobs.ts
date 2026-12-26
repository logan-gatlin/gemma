import { createPoints, createTexture, gp, input, instruments, node, number, output, points, readBuffer, texture, ui, vector, delta, type Format, type Picture, type Vector2, type Vector3 } from "@gemma/core";
import { keysOf, light, vectors } from "@gemma/core/internal.ts";
import { foresee } from "./foresee.ts";
import { compute, order } from "./pass.ts";

type Look = ReturnType<typeof look>;
interface Found { readonly position: Vector2; readonly size: number }
interface Known extends Found { readonly id: number; readonly at: number; readonly speed: Vector2 }
interface Seen { readonly picture: Picture; readonly size: Vector2 }
interface State { readonly looks: readonly Look[]; readonly known: readonly Known[]; readonly seen: Seen | null }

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

const { ceil, hypot, max, min, PI, sqrt } = Math, { minus, plus, times } = vectors;
const least = 0.125, most = 200, late = 2, memory = 0.25, patient = 0.8, near = 1e-9;
const blob = { position: vector(2), size: number(), id: number() };

function look(image: Picture, at: number) {
  const { width, height, format } = image.texture, ratio = ceil(max(width, height) / finest);
  const drawing = format === "r8" ? "r32f" : format === "rg32f" || format === "r32f" ? format : "rgba16f", shown: Format = drawing === "rgba16f" ? "rgba8" : drawing;
  const { cells, small } = compute({ width: ceil(width / ratio), height: ceil(height / ratio), images: [image],
    code: code(drawing), targets: { cells: "r32f", small: drawing } });
  order(cells);
  order(small, shown);
  return { cells, small, shown, at, ratio, size: [width, height] as const };
}

function areas({ cells, ratio, size }: Look): Found[] {
  const { width, height } = cells.texture, data = readBuffer(cells, "r32f"), parents: number[] = [], sums: Vector3[] = [];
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

const none: State = { looks: [], known: [], seen: null };
const listed = (blobs: readonly Known[]) => createPoints(blob, {
  position: blobs.flatMap(({ position }) => position), size: blobs.map(({ size }) => size), id: blobs.map(({ id }) => id),
});
const face = { width: 266, height: 154 }, rim = 5;

export default node({
  name: "Find Blobs",
  description: "Find the bright areas of a picture and follow each one under its own number",
  tags: ["track", "blob track", "blob tracking", "people counting", "count", "contour", "detect", "centroid", "camera", "tracking", "interactive", "areas", "spots", "object detection", "people"],
  accent: "#ffd166",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="6" cy="6.5" r="4.2"/><circle cx="6" cy="6.5" r="1.7" fill="currentColor" stroke="none"/><circle cx="13" cy="13" r="2.9"/><circle cx="13" cy="13" r="1.1" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to search for bright areas."),
    smallest: input(number({ min: 0, unit: "px" }), 20, "How wide an area must be to count, in pixels."),
  },
  outputs: { blobs: output(points(blob, "blob"), "The place, size and number of each area.") },
  execute({ image, smallest }, last) {
    foresee(() => keysOf(drawings).map(code));
    if (!image || smallest === null) return null;
    const size: Vector2 = [image.texture.width, image.texture.height], same = `${last.size}` === `${size}`, fresh = image !== last.image || smallest !== last.smallest;
    let { looks, known, seen }: State = same ? last as State & typeof last : none, blobs = same ? last.blobs : null;
    if (!fresh && !looks.length) return;
    const now = performance.now() / 1000;
    if (fresh) looks = [...looks, look(image, now)];
    if (now - looks[0].at >= late * delta() - near) {
      const [first, ...others] = looks, found = areas(first).filter(({ size }) => size >= patient * smallest).sort((a, b) => b.size - a.size).slice(0, most);
      looks = others;
      seen = { picture: createTexture({ ...first.small.texture, format: first.shown }, () => readBuffer(first.small, first.shown)), size: first.size };
      known = follow(found, known, smallest, 0.03 * max(...first.size), first.at).sort((a, b) => a.id - b.id);
      blobs = listed(known.filter(({ at }) => at === first.at));
    }
    return { blobs: blobs ?? listed([]), looks, known, seen, size };
  },
  display({ ports, outputs }, { seen: found = null }: Partial<State>) {
    const seen = ports.image.value ? found : null, blobs = seen && outputs.blobs;
    const { at, scale } = gp.fit(seen ? seen.size : face, face, rim);
    const position = blobs && readBuffer(blobs, "position"), size = blobs && readBuffer(blobs, "size"), id = blobs && readBuffer(blobs, "id");
    const rings = position && size && id ? Array.from({ length: size.length }, (_, i) => {
      const [x, y] = at([position[2 * i], position[2 * i + 1]]);
      return { size: size[i], x, y, r: max(3, size[i] * scale / 2), id: id[i] };
    }) : [];
    const named = [...rings].sort((a, b) => b.size - a.size).slice(0, 30);
    const panel = instruments.picturePanel(seen && seen.picture, { ...face, paint({ draw, text }) {
      const { amber, ink } = instruments;
      for (const { x, y, r } of rings) {
        draw.circle(x, y, r + 2, { stroke: "#0b1013c0", strokeWidth: 3.6 });
        draw.circle(x, y, r + 2, { stroke: amber, strokeWidth: 1.8 });
      }
      for (const { x, y, r, id } of named) {
        const wide = 9 + 7 * `${id}`.length, left = max(rim, min(face.width - rim - wide, x + 0.7 * r)), top = max(rim, y - 0.7 * r - 14);
        draw.rect(left, top, wide, 15, { radius: 7.5, fill: amber });
        text(`${id}`, left + wide / 2, top + 11.5, ink, 11.5);
      }
    } });
    return [
      ui.ports(panel, { input: "image", output: "blobs" }),
      ui.number("smallest", { step: 1 }),
    ];
  },
});
