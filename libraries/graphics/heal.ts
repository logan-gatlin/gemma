import { array, boolean, dense, input, node, number, optional, output, setting, struct, texture, vector, type Picture, type Pull, type Sets, type Vector2 } from "@gemma/core";
import { clamp, scrollPicture } from "@gemma/core/internal.ts";
import { canvas, plate, type Pen } from "@gemma/ui";
import { choose, mend, warm, type Picked, type Spot } from "./patch.ts";
import { foreseePass, pass } from "./shading.ts";

const { ceil, floor, hypot, log2, max, min, round } = Math;
const width = 512, height = 320, brass = "#ffd38b", limits = { min: 0, max: 1 };
const center = [0.5, 0.5] as const, auto = [-1, -1] as const;
const point = vector(2, limits), radius = number({ min: 0.00001, max: 0.2 });
const spot = struct({ path: array(point), source: vector(2), sample: optional(struct({ shift: vector(2), weak: boolean() })), radius, clone: boolean() });

const magnify = `input image: texture;
input start: vec2f;
input scale: f32;
fn draw(at: vec2f) -> vec4f {
  let p = (at - start) / scale;
  let extent = vec2f(textureDimensions(image));
  if (any(p < vec2f(0)) || any(p >= extent)) { return vec4f(0.009, 0.012, 0.015, 1); }
  if (scale >= 1) { return textureLoad(image, vec2i(p), 0); }
  let count = min(6, i32(ceil(0.5 / scale)));
  var sum = vec4f(0);
  for (var j = 0; j < count; j++) {
    for (var i = 0; i < count; i++) {
      let offset = ((vec2f(f32(i), f32(j)) + 0.5) / f32(count) - 0.5) / scale;
      sum += textureSampleLevel(image, smoothly, (p + offset) / extent, 0);
    }
  }
  return sum / f32(count * count);
}`;

function frame(image: Picture, zoom: number, place: Vector2) {
  const fit = min(width / image.width, height / image.height), scale = max(zoom, fit);
  const w = image.width * scale, h = image.height * scale;
  const origin = (side: number, length: number, t: number) => length <= side ? (side - length) / 2 : clamp(round(side / 2 - t * length), side - length, 0);
  const x = origin(width, w, place[0]), y = origin(height, h, place[1]);
  return {
    fit, scale, w, h, x, y, start: [x, y], unit: min(w, h),
    at: ([u, v]: Vector2): Vector2 => [x + u * w, y + v * h],
    from: (a: number, b: number): Vector2 => [clamp((a - x) / w), clamp((b - y) / h)],
  };
}

type Frame = ReturnType<typeof frame>;
const remove = (spots: readonly Spot[], i: number) => ({ spots: spots.toSpliced(i, 1), selected: -1 });
const move = ([x, y]: Vector2, dx: number, dy: number): Vector2 => [clamp(x + dx), clamp(y + dy)];

function paint(image: Picture, frame: Frame, spots: readonly Spot[], radius: number, clone: boolean) {
  const line: Vector2[] = [];
  return {
    selected: spots.length, editing: false, hidden: false,
    spots: ({ x, y, from, held }: Pull) => {
      if (!line.length) line.push(frame.from(from.x, from.y));
      const end = frame.from(x, y), [u, v] = line.at(-1)!;
      if (hypot((end[0] - u) * frame.w, (end[1] - v) * frame.h) >= 0.6) line.push(end);
      const spot = { path: line.slice(), radius, clone, source: auto };
      return [...spots, held ? spot : { ...spot, sample: choose(image, spot) }];
    },
  };
}

function rings(p: Pen, image: Picture, frame: Frame, spots: readonly Spot[], picked: readonly Picked[], selected: number, pan: boolean, editing: boolean) {
  const { at, w, h, unit } = frame;
  const circle = ([x, y]: Vector2, radius: number, stroke: string) => {
    p.circle(x, y, radius, { stroke: "#101419aa", width: 3 });
    p.circle(x, y, radius, { stroke, width: 1.3 });
  };
  for (const i of [...spots.keys()].filter(i => i !== selected).concat(selected)) {
    const patch = spots[i];
    if (!patch) continue;
    const { path, radius, clone } = patch, anchor = path[0], dest = at(anchor);
    const r = max(2, radius * unit), active = selected === i, offset = picked[i]?.offset;
    const source = patch.source[0] >= 0 ? patch.source : offset && move(anchor, ...offset);
    if (!source) {
      circle(dest, active ? r : 3.5, "#fff8e7");
      continue;
    }
    const pos = at(source);
    const sample = ({ from }: Pull) => active && hypot(from.x - pos[0], from.y - pos[1]) <= hypot(from.x - dest[0], from.y - dest[1]);
    const onDrag: Sets = {
      selected: i, editing: pull => !sample(pull),
      spots: pull => {
        const { dx, dy } = pull;
        if (!dx && !dy) return spots;
        const shift = (place: Vector2) => move(place, dx / w, dy / h);
        return spots.with(i, { path: sample(pull) ? path : path.map(shift), radius, clone, source: sample(pull) ? shift(source) : source });
      },
    };
    const onRightPress: Sets = {
      selected: pull => sample(pull) ? i : -1, editing: false,
      spots: pull => {
        if (!sample(pull)) return spots.toSpliced(i, 1);
        const before = mend(image, spots.slice(0, i), picked).image;
        return spots.with(i, { ...patch, source: auto, sample: choose(before, patch) });
      },
    };
    const rim = picked[i]?.sample?.weak ? "#ff934f" : "#fff8e7";
    if (active) {
      const dx = pos[0] - dest[0], dy = pos[1] - dest[1], length = hypot(dx, dy);
      if (length > 2 * r) {
        const line: Vector2[] = [[dest[0] + r * dx / length, dest[1] + r * dy / length], [pos[0] - r * dx / length, pos[1] - r * dy / length]];
        p.path(line, { stroke: "#0e1115af", width: 3 });
        p.path(line, { stroke: brass, width: 1.2 });
      }
      if (path.length > 1) p.path(path.map(at), { stroke: "#fff8e7a6", width: 1 });
      circle(dest, r, rim);
      if (editing) circle(dest, r + 3, rim);
      circle(pos, r, brass);
      const [x, y] = pos;
      p.path(`M${x - 4} ${y}h8M${x} ${y - 4}v8`, { stroke: brass, width: 1.6 });
      if (!pan) p.circle(...pos, max(10, r), { cursor: "grab", onDrag, onRightPress });
    } else circle(dest, 3.5, rim);
    if (pan) continue;
    p.circle(...dest, active ? max(9, r) : 8, { cursor: "grab", onDrag, onRightPress });
    if (active && r >= 14) {
      const sign = pos[0] > dest[0] ? -1 : 1;
      const size = ({ dx }: Pull) => clamp(radius + sign * dx / unit, min(0.2, frame.scale / unit), 0.2);
      p.circle(dest[0] + sign * r, dest[1], 3.5, { fill: "#fff8e7", stroke: "#141b20", width: 1 });
      p.circle(dest[0] + sign * r, dest[1], 8, { cursor: "ew-resize", onDrag: {
        editing: true, spots: pull => spots.with(i, { ...patch, radius: size(pull) }),
      } });
    }
  }
}

function tool(p: Pen, x: number, onPress: Sets | false, path: string, down = false) {
  p.rect(x, 5, 37, 34, { radius: 7, fill: down ? "down" : "key", lift: down ? 0 : 1.5, cursor: "pointer", onPress });
  p.path(`M${x + 18.5} 22` + path, { stroke: !onPress ? "quiet" : down ? "#804811" : "bright", width: 1.7 });
}

export default node({
  name: "Heal", accent: brass,
  description: "Click dust or paint over a scratch. Drag the gold ring if the repair is marked orange. Right-click a spot to remove it",
  tags: ["retouch", "healing brush", "clone stamp", "dust", "scratch", "blemish", "patch", "photography", "repair", "spot", "inpaint"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.4">
    <g transform="rotate(-45 9 9)"><rect x=".6" y="5.2" width="16.8" height="7.6" rx="3.8"/><rect x="6" y="5.2" width="6" height="7.6" fill="currentColor" fill-opacity=".3"/><path d="M3 9h1m10 0h1"/></g>
  </svg>`,
  settings: {
    spots: setting(array(spot), [], "", { check(spots) { if (spots.some(s => !s.path.length)) throw "A spot needs a point"; } }),
    editing: setting(boolean(), false),
    selected: setting(number({ min: -1, step: 1 }), -1),
    radius: setting(radius, 0.03), clone: setting(boolean(), false),
    zoom: setting(number({ min: 0, max: 16 }), 0), place: setting(point, center),
    pan: setting(boolean(), false), hidden: setting(boolean(), false),
  },
  inputs: { image: input(texture(), null, "The photo or film to retouch.") },
  outputs: { image: output(texture(), "The retouched picture, without the rings.") },
  execute({ image, spots, zoom, place }, last) {
    warm();
    foreseePass(() => [magnify]);
    if (!image) return { image: null, view: null, picked: last.picked ?? [] };
    const result = spots.length ? mend(image, dense(spots), last.picked ?? []) : { image, picked: [] };
    const { start, scale } = frame(image, zoom, place);
    return { ...result, view: pass(magnify, { image: result.image, start, scale, size: [width, height] }).image };
  },
  display({ image, zoom, place, spots: stored, selected, editing, radius: next, clone: stamp, pan, hidden }, { image: result, view, picked }) {
    const spots: readonly Spot[] = dense(stored), chosen = spots[selected], lens = image && frame(image, zoom, place);
    const edit = editing && chosen, radius = edit ? edit.radius : next, clone = edit ? edit.clone : stamp;
    const finish = { selected: -1, editing: false };
    const photo = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!image || !result || !lens || !view) return;
      p.show(view, 0, 0, width, height);
      const { x, y, w, h, from } = lens;
      if (pan) p.rect(0, 0, width, height, { cursor: "grab", onDrag: { place: ({ dx, dy }) => from(width / 2 - dx, height / 2 - dy) } });
      else p.rect(max(0, x), max(0, y), min(w, width), min(h, height), { cursor: "crosshair", onDrag: paint(result, lens, spots, next, stamp), onRightPress: finish });
      if (!hidden) rings(p, image, lens, spots, picked ?? [], selected, pan, editing);
      p.rect(1, 1, width - 2, height - 2, { stroke: "#11171b96", width: 2, radius: 3 });
    }).overflowHidden().ports({ input: "image", output: "image" });
    if (lens) {
      const scale = ({ dy }: Pull) => clamp(lens.scale * 2 ** dy, lens.fit, max(16, lens.fit));
      scrollPicture(photo, {
        zoom: pull => scale(pull) <= lens.fit ? 0 : scale(pull),
        place: pull => {
          const { x, y } = pull, k = lens.scale / scale(pull);
          return lens.from(x + (width / 2 - x) * k, y + (height / 2 - y) * k);
        },
      });
    }
    const bar = canvas(width, 44, p => {
      const mode = (clone: boolean) => ({ pan: false, hidden: false, ...edit ? { spots: spots.with(selected, { ...edit, clone }) } : { ...finish, clone } });
      tool(p, 2, mode(false), "m-9 3 12-12q3-3 6 0t0 6l-12 12q-3 3-6 0t0-6zm4-4 6 6m-2-10 6 6", !pan && !clone);
      tool(p, 44, mode(true), "m-8 4v-3q0-2 5-2l-1-6a4 4 0 0 1 8 0l-1 6q5 0 5 2v3zm0 4h16", !pan && clone);
      const short = image ? min(image.width, image.height) : 480, diameter = max(2, round(2 * short * radius));
      const size = ({ dx }: Pull) => clamp(radius * 2 ** (dx / 32), min(0.2, 1 / short), 0.2);
      p.rect(89, 5, 126, 34, { fill: "hole", radius: 9 });
      p.rect(92, 7, 65, 29, { fill: ["#899798", "#333e45", 90], radius: 6 });
      for (let k = 0; k < 10; k++) {
        const x = 94 + k * 6 + (6 * (log2(diameter) + 1) % 6);
        p.rect(x, 9, 2, 25, { fill: "#11181daa", radius: 1 });
        p.rect(x + 2, 9, 1, 24, "#e4efe959");
      }
      p.show("Ø" + diameter, 160, 6, 51, 31, { color: brass, size: 14, align: "center" });
      p.rect(89, 3, 126, 38, { cursor: "ew-resize", onDrag: edit ? { spots: (pull: Pull) => spots.with(selected, { ...edit, radius: size(pull) }) } : { ...finish, radius: size } });
      const scale = lens?.scale ?? 1, fit = lens?.fit ?? 1;
      tool(p, 224, { pan: !pan }, "m-7 3v-9a1.8 1.8 0 0 1 3.6 0v5-8a1.8 1.8 0 0 1 3.6 0v8-7a1.8 1.8 0 0 1 3.6 0v7-5a1.8 1.8 0 0 1 3.6 0v9q0 7-7 7h-1q-3 0-5-3l-5-7q1-3 4 0z", pan);
      tool(p, 268, scale > fit && { zoom: 2 ** (ceil(log2(scale)) - 1) <= fit ? 0 : 2 ** (ceil(log2(scale)) - 1) }, "m-7 0h14");
      p.show(lens ? round(scale * 100) + "%" : "—", 309, 5, 65, 34, { fill: "glass", color: "bright", size: 14, align: "center", radius: 6, cursor: "pointer", onPress: { zoom: 0, place: center, pan: false } });
      tool(p, 378, scale < 16 && { zoom: 2 ** (floor(log2(scale)) + 1) }, "m-7 0h14m-7-7v14");
      tool(p, 431, { ...finish, hidden: !hidden }, "m-10 0q10-14 20 0-10 14-20 0zm7 0a3 3 0 1 0 6 0 3 3 0 1 0-6 0" + (hidden ? "m-5 8 16-16" : ""), hidden);
      tool(p, 473, !!chosen && remove(spots, selected), "m-6-5 1 13h10l1-13m-14 0h16m-11-2v-2h6v2m-5 5v7m4-7v7");
    });
    return plate(photo, bar);
  },
});
