import { delta, glance, gp, input, instruments, node, number, output, texture, ui, type Picture, type Table, type Vector2 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
import { pin } from "./board.ts";
import { budget, paintedOf } from "./pass.ts";
import { layered, layers } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";
import { pixels } from "./size.ts";

interface Kept { readonly image: Picture; readonly from: number; readonly until: number | null }
interface Known { readonly shelf?: readonly Kept[]; readonly hz?: number; readonly calm?: number | null }
interface Sheet { readonly age: number; readonly image: Picture | null }

const { ceil, floor, hypot, log, max, min, round } = Math, { plus } = vectors;
const most = 120, group = 13;
const strides: Table<number> = { rgba16f: 8, r8: 1 };

const codes = new Map<string, string>();
function codeOf(count: number, first: boolean, last: boolean) {
  const key = [count, first, last].join();
  let code = codes.get(key);
  if (!code) {
    const seen = (i: number) => `look(image${i}, at)`;
    const steps = Array.from({ length: count - 1 }, (_, i) => `
  if (ago <= ages[${i}].y) { return ${seen(i)}; }
  if (ago < ages[${i + 1}].x) { return mix(${seen(i)}, ${seen(i + 1)}, (ago - ages[${i}].y) / (ages[${i + 1}].x - ages[${i}].y)); }`);
    code = layers(count) + `input map: texture;
${first ? "" : "input before: texture;"}
input span: f32;
input ages: array<vec2f>;
fn draw(at: vec2f) -> vec4f {
  let ago = span * saturate(look(map, at).r);
  ${first ? "" : "if (ago <= ages[0].y) { return textureLoad(before, vec2i(at), 0); }"}
  ${last ? "" : `if (ago > ages[${count - 1}].y) { return vec4f(0); }`}${steps.join("")}
  return ${seen(count - 1)};
}`;
    codes.set(key, code);
  }
  return code;
}

function cut(shelf: readonly Kept[], map: Picture, span: number, tick: number) {
  const ages = shelf.map(({ from, until }) => [tick - (until ?? tick), tick - from]);
  const size = pixels(shelf[0].image), shade = paintedOf(map);
  function drawn(before: Picture | null, i: number) {
    const part = shelf.slice(i, i + group), last = i + group >= shelf.length;
    return pass(codeOf(part.length, !before, last), { size, ...layered(part.map(({ image }) => image)), map: shade, before, span, ages: ages.slice(i, i + group) }).image;
  }
  let image = drawn(null, 0);
  for (let i = group - 1; i < shelf.length - 1; i += group - 1) image = drawn(image, i);
  return image;
}

const wishes = { tick: -1, all: 0, now: 0 };
function roomFor({ texture: { width, height, format } }: Picture, span: number, tick: number) {
  const wish = min(most, ceil(span) + 2), bytes = width * height * (strides[format] ?? 4);
  if (tick !== wishes.tick) Object.assign(wishes, { tick, all: wishes.now, now: 0 });
  wishes.now += wish * bytes;
  return max(3, floor(wish * min(1, budget.card / 2 / max(wishes.all, wishes.now))));
}

function shelve([last, ...older]: readonly Kept[], image: Picture, tick: number, gap: number, span: number, room: number) {
  if (last && last.until === null && last.image !== image) last = { ...last, until: tick - 1 };
  let shelf = last ? [last, ...older] : [];
  if (last?.until !== null && !(tick - last?.from < gap)) shelf.unshift({ image, from: tick, until: null });
  const end = shelf.findIndex(({ until }) => until !== null && tick - until >= span);
  if (end >= 0) shelf = shelf.slice(0, end + 1);
  while (shelf.length > room) {
    let least = 1;
    for (let i = 2; i < shelf.length - 1; i++) if (shelf[i - 1].from - shelf[i + 1].from < shelf[least - 1].from - shelf[least + 1].from) least = i;
    shelf.splice(least, 1);
  }
  return shelf;
}

function sheets(shelf: readonly Kept[], tick: number, span: number) {
  const step = span / 6, marks: Sheet[] = [];
  for (let mark = floor(tick / step) * step; tick - mark <= span; mark -= step)
    marks.push({ age: (tick - mark) / span, image: shelf.find(({ from }) => from <= mark)?.image ?? null });
  return marks;
}

const well = { width: 214, height: 172 }, gap = 6, width = 2 * well.width + gap;
const box = { left: 13, bottom: well.height - 27, width: 122, height: 88 }, way: Vector2 = [64, -50], long = hypot(...way), ahead: Vector2 = [way[0] / long, way[1] / long];
const time = (seconds: number) => instruments.numberText(seconds < 60 ? Number(seconds.toPrecision(3)) : seconds, { format: "duration" });
const share = (length: number) => min(1, log(1 + 20 * length) / log(201));

export default node({
  name: "Time Map",
  description: "Show every pixel of a picture as it was a while ago. The brighter the map, the longer ago",
  tags: ["time machine", "time displacement", "slit scan", "time warp", "echo", "history", "temporal", "delay", "rolling shutter", "time slice", "lag", "offset"],
  accent: "#ffbc73",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7.5 5V2H16V10.5H13M4.7 8V5H13V13.3H10.5" stroke-opacity=".55"/><path d="M2 8H10.3V16H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14C6 14 7 9.5 10.3 9.5"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The moving picture whose past is shown."),
    map: input(texture(), null, "How long ago each pixel is shown: black is now, white the longest ago."),
    delay: input(number({ min: 0, unit: "s" }), 1, "How long ago the white parts are shown, in seconds."),
  },
  outputs: { image: output(texture(), "The picture put together from different moments.") },
  execute({ image, map, delay }, { shelf: old = [], hz: known = 0, calm }: Known) {
    foreseePass(() => Array.from({ length: group }, (_, i) => i + 1).flatMap(count => [true, false].flatMap(first => (count < group ? [true] : [true, false]).map(last => codeOf(count, first, last)))));
    if (!image || delay === null) return null;
    if (calm === delay && old[0]?.image === image) return { image: map && image };
    const hz = max(known, round(1 / delta())), tick = round(performance.now() / 1000 * hz), span = delay * hz, room = roomFor(image, span, tick), every = max(1, ceil(span / (room - 2)));
    const shelf = shelve(hz > known ? [] : old, image, tick, every, span, room), seen = shelf[0].until === null ? shelf : [{ image, from: tick, until: null }, ...shelf];
    const still = tick - seen[0].from >= span;
    return {
      image: map && (seen.length > 1 && !still ? cut(seen, map, span, tick) : image), shelf, hz, calm: still ? delay : null,
      kept: shelf.length, every: every / hz, sheets: span ? sheets(seen, tick, span) : [],
    };
  },
  actions: {
    stretch({ start: { delay }, dx, dy, moved }) {
      if (delay === null) return {};
      const part = (pull: number) => clamp(share(delay) + pull / long);
      return { delay: moved(delay, (dx * way[0] + dy * way[1]) / long, pull => (201 ** part(pull) - 1) / 20) };
    },
  },
  display(context, { kept = 0, every = 0, sheets = [] }: { readonly kept?: number; readonly every?: number; readonly sheets?: readonly Sheet[] }) {
    const { ports, outputs } = context, image = ports.image.value, map = ports.map.value, result = outputs.image;
    const delay = instruments.sample(context, "delay"), locked = ports.delay.connected, fault = instruments.faultOf(result);
    const shown = image && map && delay !== null && kept > 0, part = shown ? share(delay) : 0;
    const [, , w, h] = shown ? gp.fit(image.texture, box).box : [0, 0, 0, 0];
    const back = (age: number): Vector2 => [box.left + age * part * way[0], box.bottom - h + age * part * way[1]];
    const corner = (age: number) => plus(back(age), [w, h]), knob = corner(1);
    const face = instruments.face(width, well.height, p => {
      const { amber, dim, ivory, low, mint } = instruments, second = well.width + gap;
      p.well(0, 0, well.width, well.height);
      p.well(second, 0, well.width, well.height);
      if (result) p.picture(result, second + 6, 6, well.width - 12, well.height - 12, { backed: true });
      else p.note("—", { x: second + well.width / 2, room: well.width });
      if (!shown) return p.note("—", { x: well.width / 2, room: well.width });
      for (const { age, image } of [...sheets].reverse()) {
        if (image) p.draw.image(image, ...back(age), w, h, { opacity: 0.6 });
        p.draw.rect(...back(age), w, h, { stroke: image ? "#0b1013" : dim, strokeWidth: 1 });
      }
      p.draw.image(image, ...back(0), w, h, { opacity: 0.6 });
      p.draw.rect(...back(0), w, h, { stroke: ivory, strokeWidth: 1.2 });
      p.guide(lines(map, ([x, y], age) => plus(back(age), [x * w, y * h])), mint, 1.2);
      const color = locked ? mint : amber, far = part * long, aside = (along: number, out: number) => plus(plus(corner(0), ahead, along), [-ahead[1], ahead[0]], out);
      for (const along of [0, far]) p.line(...aside(along, 3), ...aside(along, 10.5), color, 1.2);
      p.span(...aside(0, 8), ...aside(far, 8), color);
      pin(p, knob, { locked, dot: amber });
      p.text(`${kept} ${kept === 1 ? "picture" : "pictures"}, every ${time(every)}`, 12, well.height - 9, low, 11, "start", well.width - 24);
    });
    return [
      instruments.mount(fault ? instruments.picturePanel(null, { width, height: well.height, fault })
        : ui.fixed(width, well.height, face.children(shown ? [instruments.grip(knob, !locked && "stretch")] : [])),
      { image: 56, map: 116 }, { image: well.height / 2 }),
      ui.number("delay"),
    ];
  },
});

function lines(map: Picture, place: (at: Vector2, age: number) => Vector2) {
  const seen = glance(map, "r8");
  if (!seen) return "M0 0";
  const level = (x: number, y: number) => seen.data[min(seen.height - 1, floor(y * seen.height)) * seen.width + min(seen.width - 1, floor(x * seen.width))] / 255;
  const line = (spot: (t: number) => Vector2) => gp.trail(Array.from({ length: 33 }, (_, i) => {
    const at = spot(i / 32);
    return place(at, level(...at));
  }));
  return [...Array.from({ length: 9 }, (_, i) => line(t => [i / 8, t])), ...Array.from({ length: 6 }, (_, i) => line(t => [t, i / 5]))].join("");
}
