import { createPoints, createTexture, input, instruments, light, number, points, readBuffer, texture, ui, vector } from "@gemma/core";
import { compute, order } from "./pass.js";

const brightness = {
  rg32f: "length(c.xy)", r32f: "c.r", r8: "c.r",
  colored: "c.a * brightnessOf(vec4f(displayRGB(c.rgb / max(c.a, 1e-5)), 1))",
};
const drawings = { rg32f: "rg32float", r32f: "r32float", rgba16f: "rgba16float" };
const code = (kind, ratio, drawing) => `@group(0) @binding(0) var cells: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var small: texture_storage_2d<${drawings[drawing]}, write>;
@group(0) @binding(2) var picture: texture_2d<f32>;
${light.wgsl}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(cells))) { return; }
  let end = min((id.xy + 1u) * ${ratio}u, textureDimensions(picture));
  var lit = 0.0;
  var sum = vec4f(0);
  var count = 0.0;
  for (var y = id.y * ${ratio}u; y < end.y; y += ${max(1, ratio >> 3)}u) {
    for (var x = id.x * ${ratio}u; x < end.x; x += ${max(1, ratio >> 3)}u) {
      let c = textureLoad(picture, vec2u(x, y), 0);
      sum += c;
      count += 1.0;
      if (${kind} >= 0.5) { lit += ${max(1, ratio >> 3) ** 2 / ratio ** 2}; }
    }
  }
  textureStore(cells, id.xy, vec4f(lit));
  textureStore(small, id.xy, sum / count);
}`;

const { ceil, hypot, max, min, PI, sqrt } = Math;
const finest = 320, least = 0.125, most = 200, late = 2, memory = 0.25, patient = 0.8;
const blob = { position: vector(2), size: number(), id: number() };

function look(image, tick) {
  const { width, height, format } = image.texture, ratio = ceil(max(width, height) / finest);
  const drawing = format === "r8" ? "r32f" : format in brightness ? format : "rgba16f", shown = drawing === "rgba16f" ? "rgba8" : drawing;
  const { cells, small } = compute({ width: ceil(width / ratio), height: ceil(height / ratio), images: [image],
    code: code(brightness[format] ?? brightness.colored, ratio, drawing), targets: { cells: "r32f", small: drawing } });
  order(cells);
  order(small, shown);
  return { cells, small, shown, tick, ratio, size: [width, height] };
}

function areas({ cells, ratio, size }) {
  const { width, height } = cells.texture, data = readBuffer(cells, "r32f"), parents = [], sums = [];
  const root = i => {
    while (parents[i] !== i) i = parents[i] = parents[parents[i]];
    return i;
  };
  let above = [];
  for (let y = 0, i = 0; y < height; y++) {
    const row = [];
    let next = 0;
    for (let x = 0; x < width; x++, i++) {
      if (data[i] < least) continue;
      const start = x, sum = [0, 0, 0];
      for (; x < width && data[i] >= least; x++, i++) sum[0] += data[i], sum[1] += data[i] * (x + 0.5), sum[2] += data[i] * (y + 0.5);
      let own = -1;
      while (next < above.length && above[next].end < start) next++;
      for (let k = next; k < above.length && above[k].start <= x; k++) {
        const other = root(above[k].label);
        if (own < 0) own = other;
        else if (other !== own) {
          parents[other] = own;
          sums[own] = sums[own].map((n, i) => n + sums[other][i]);
        }
      }
      if (own < 0) {
        own = parents.length;
        parents.push(own);
        sums.push(sum);
      } else sums[own] = sums[own].map((n, i) => n + sum[i]);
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

function follow(found, known, smallest, reach, tick, hold) {
  const pairs = found.flatMap((now, i) => known.flatMap((old, k) => {
    const ahead = (tick - old.tick), far = hypot(...now.position.map((n, axis) => n - old.position[axis] - ahead * old.speed[axis]));
    return far < reach + (now.size + old.size) / 2 ? { far, i, k } : [];
  })).sort((a, b) => a.far - b.far);
  const names = new Map(), kept = new Set();
  for (const { i, k } of pairs) if (!names.has(i) && !kept.has(k)) {
    names.set(i, known[k]);
    kept.add(k);
  }
  const lost = known.filter((old, k) => !kept.has(k) && tick - old.tick < hold), taken = new Set([...names.values(), ...lost].map(({ id }) => id));
  let id = 1;
  return [...lost, ...found.flatMap((now, i) => {
    const old = names.get(i);
    if (old) return { ...now, id: old.id, tick, speed: now.position.map((n, axis) => (n - old.position[axis]) / (tick - old.tick)) };
    if (now.size < smallest) return [];
    while (taken.has(id)) id++;
    taken.add(id);
    return { ...now, id, tick, speed: [0, 0] };
  })];
}

const listed = blobs => createPoints(blob, {
  position: blobs.flatMap(({ position }) => position), size: blobs.map(({ size }) => size), id: blobs.map(({ id }) => id),
});
const face = { width: 266, height: 154 }, rim = 5;

export default {
  name: "Find Blobs",
  description: "Find the bright areas of a picture and follow each one under its own number",
  tags: ["blob track", "blob tracking", "tracking", "track", "people counting", "count", "contour", "detect", "centroid", "interactive", "camera", "areas", "spots"],
  accent: "#ffd166",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="6" cy="6.5" r="4.2"/><circle cx="6" cy="6.5" r="1.7" fill="currentColor" stroke="none"/><circle cx="13" cy="13" r="2.9"/><circle cx="13" cy="13" r="1.1" fill="currentColor" stroke="none"/>
  </svg>`,
  stateful: true,
  inputs: {
    image: [texture(), "The picture to search for bright areas."],
    smallest: input(number(), 20, "How wide an area must be to count, in pixels."),
  },
  outputs: { blobs: [points(blob, "blob"), "The place, size and number of each area."] },
  execute({ inputs: { image, smallest }, changed, tick, simulationHz, previous, saveState, report, rest }) {
    if (!image || smallest === null) return null;
    let { looks = [], known = [], size, seen = null } = previous?.state ?? {}, { blobs } = previous?.outputs ?? {};
    if (`${size}` !== `${[image.texture.width, image.texture.height]}`) looks = [], known = [], blobs = seen = null;
    if (!previous || changed("image") || changed("smallest")) looks = [...looks, look(image, tick)];
    if (tick - looks[0]?.tick >= late) {
      const [first, ...others] = looks, found = areas(first).filter(({ size }) => size >= patient * smallest).sort((a, b) => b.size - a.size).slice(0, most);
      looks = others;
      seen = { picture: createTexture({ ...first.small.texture, format: first.shown }, () => readBuffer(first.small, first.shown)), size: first.size };
      known = follow(found, known, smallest, 0.03 * max(...first.size), first.tick, memory * simulationHz).sort((a, b) => a.id - b.id);
      blobs = listed(known.filter(({ tick }) => tick === first.tick));
    }
    report(seen);
    saveState({ looks, known, seen, size: [image.texture.width, image.texture.height] });
    if (!looks.length) rest();
    return { blobs: blobs ?? listed([]) };
  },
  display(context) {
    const { ports, output, report } = context, image = ports.image.value && report?.picture, blobs = output("blobs");
    const [width, height] = image ? report.size : [face.width, face.height], scale = min((face.width - 2 * rim) / width, (face.height - 2 * rim) / height);
    const middle = [face.width / 2, face.height / 2];
    const rings = image && blobs ? Array.from({ length: blobs.length }, (_, i) => {
      const [position, size, id] = ["position", "size", "id"].map(name => readBuffer(blobs, name));
      return { size: size[i], x: middle[0] + position[2 * i] * scale, y: middle[1] - position[2 * i + 1] * scale, r: max(3, size[i] * scale / 2), id: id[i] };
    }) : [];
    const named = [...rings].sort((a, b) => b.size - a.size).slice(0, 30);
    const panel = instruments.picturePanel(image, { ...face, paint({ draw, text }) {
      const { amber, ink } = instruments;
      for (const { x, y, r } of rings) {
        draw.circle(x, y, r + 2, { stroke: "#0b1013c0", strokeWidth: 3.6 });
        draw.circle(x, y, r + 2, { stroke: amber, strokeWidth: 1.8 });
      }
      for (const { x, y, r, id } of named) {
        const wide = 9 + 7 * `${id}`.length, left = max(rim, min(face.width - rim - wide, x + 0.7 * r)), top = max(rim, y - 0.7 * r - 14);
        draw.rect(left, top, wide, 15, { radius: 7.5, fill: amber });
        text(left + wide / 2, top + 11.5, `${id}`, ink, 11.5);
      }
    } });
    return [
      ui.ports(panel, { input: "image", output: "blobs" }),
      ui.number("smallest", { unit: "px", min: 0, step: 1 }),
    ];
  },
};
