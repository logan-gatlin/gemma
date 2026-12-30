import { all, delta, gp, type Glance, type Picture, type Vector2, type Seconds } from "@gemma/core";
import { canvas, field, moved, plate, row, screen, words } from "@gemma/ui";
import { clamp, period, previewAmong, vectors, plugged } from "@gemma/core/internal.ts";
import { sampled } from "./monitor.ts";
import { grip, guide } from "./ring.ts";
import { budget, paintedOf, pixelsAs, roomOf } from "./pass.ts";
import { layered, layers } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";
import { pixels } from "./size.ts";

interface Kept { readonly image: Picture; readonly from: number; readonly until: number | null }
interface History { readonly shelf: readonly Kept[]; readonly calm: number | null; readonly every: number; readonly sheets: readonly Sheet[] }
interface Sheet { readonly age: number; readonly image: Picture | null }

const { ceil, floor, hypot, log, max, min } = Math, { plus } = vectors;
const most = 120, group = 13;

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
function roomFor(image: Picture, span: number, tick: number) {
  const wish = min(most, ceil(span / period()) + 2);
  if (tick !== wishes.tick) Object.assign(wishes, { tick, all: wishes.now, now: 0 });
  wishes.now += wish * roomOf(image);
  return max(3, floor(wish * min(1, budget.card / 2 / max(wishes.all, wishes.now))));
}

function shelve([last, ...older]: readonly Kept[], image: Picture, tick: number, gap: number, span: number, room: number) {
  if (last && last.until === null && last.image !== image) last = { ...last, until: Math.max(last.from, tick - delta()) };
  let shelf = last ? [last, ...older] : [];
  if (last?.until !== null && !(tick - last?.from < gap - 1e-9)) shelf.unshift({ image, from: tick, until: null });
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
  for (let i = 0; i <= 6; i++) {
    const mark = (floor(tick / step) - i) * step;
    if (tick - mark <= span) marks.push({ age: (tick - mark) / span, image: shelf.find(({ from }) => from <= mark)?.image ?? null });
  }
  return marks;
}

const well = { width: 214, height: 172 };
const box = { left: 13, bottom: well.height - 27, width: 122, height: 88 }, way: Vector2 = [64, -50], long = hypot(...way);
const share = (length: number) => min(1, log(1 + 20 * length) / log(201));

type Row = {
  /** The moving picture whose past is shown. */
  image: Picture | null;
  /** How long ago each pixel is shown: black is now, white the longest ago. */
  map: Picture | null;
  /** How long ago the white parts are shown, in seconds. */
  delay: Seconds<0> | null;
};

type Result = {
  /** The picture put together from different moments. */
  image: Picture | null;
};

export default class TimeMap {
  static meta = {
    name: "Time Map",
    description: "Show every pixel of a picture as it was a while ago. The brighter the map, the longer ago",
    tags: ["time machine", "time displacement", "slit scan", "time warp", "echo", "history", "temporal", "delay", "rolling shutter", "time slice", "lag", "offset"],
    accent: "#ffbc73",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M7.5 5V2H16V10.5H13M4.7 8V5H13V13.3H10.5" stroke-opacity=".55"/><path d="M2 8H10.3V16H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14C6 14 7 9.5 10.3 9.5"/>
    </svg>`,
  };
  delay: Seconds<0> = 1;

  private history: (History | undefined)[] = [];

  execute(given: readonly Row[]): Result[] {
    this.history.length = given.length;
    foreseePass(() => Array.from({ length: group }, (_, i) => i + 1).flatMap(count => [true, false].flatMap(first => (count < group ? [true] : [true, false]).map(last => codeOf(count, first, last)))));
    return given.map(({ image, map, delay }, i) => {
      if (!image || delay === null) {
        this.history[i] = undefined;
        return { image: null };
      }
      const { shelf: old = [], calm } = this.history[i] ?? {};
      if (calm === delay && old[0]?.image === image) return { image: map && image };
      const tick = performance.now() / 1000, span = delay, room = roomFor(image, span, tick), every = period() * max(1, ceil(span / (period() * (room - 2))));
      const shelf = shelve(old, image, tick, every, span, room), seen = shelf[0].until === null ? shelf : [{ image, from: tick, until: null }, ...shelf];
      const still = tick - seen[0].from >= span;
      this.history[i] = { shelf, calm: still ? delay : null, every, sheets: span ? sheets(seen, tick, span) : [] };
      return { image: map && (seen.length > 1 && !still ? cut(seen, map, span, tick) : image) };
    });
  }

  display({ image, map, delay }: Row) {
    const { outputs, index } = all<TimeMap>(), result = outputs[index]?.image;
    const { shelf, every = 0, sheets = [] } = this.history[index] ?? {}, kept = shelf?.length ?? 0;
    const seen = map && sampled(map), stack = canvas(well.width, well.height, p => {
      p.rect(0, 0, well.width, well.height, "glass");
      if (!image || !kept || delay === null || seen === undefined)
        return p.show(seen === undefined ? map : image, 5, 5, well.width - 10, well.height - 10);
      const part = share(delay), [x, , w, h] = gp.fit(image, box).box;
      const back = (age: number): Vector2 => [box.left + x + age * part * way[0], box.bottom - h + age * part * way[1]];
      const shown = sheets.filter(sheet => sheet.image).length;
      for (const { age, image: frame } of [...sheets].reverse()) {
        if (frame) p.show(frame === image ? image : previewAmong(frame, shown), ...back(age), w, h, { opacity: 0.6 });
        p.rect(...back(age), w, h, { stroke: frame ? "#0b1013" : "faint" });
      }
      p.show(image, ...back(0), w, h, { opacity: 0.6 });
      p.rect(...back(0), w, h, { stroke: "bright" });
      if (seen) guide(p, lines(seen, ([x, y], age) => plus(back(age), [x * w, y * h])), true);
      const corner = (age: number) => plus(back(age), [w, h]);
      p.path([corner(0), corner(1)], { stroke: plugged("delay") ? "cable" : "hand", width: 2 });
      grip(p, corner(1), "delay", ({ dx, dy }) => {
        const pull = (dx * way[0] + dy * way[1]) / long;
        return { delay: pull ? Number(((201 ** clamp(moved(part, pull, 1 / long)) - 1) / 20).toPrecision(3)) : delay };
      });
      p.show(`${kept} × ${words(every < 60 ? Number(every.toPrecision(3)) : every, "s")}`, 12, well.height - 22, well.width - 24, 18, { size: 12, align: "start", color: "quiet" });
    }).ports({ input: "image", at: 1 / 3 }).ports({ input: "map", at: 2 / 3 });
    return plate(row(stack, screen(result, well).ports({ output: "image" })), field("delay").height(36));
  }
}

function lines(seen: Glance, place: (at: Vector2, age: number) => Vector2) {
  const { width, height, data } = seen, wide = data.length / (width * height), along = Array.from({ length: 33 }, (_, i) => i / 32);
  const spots = [...Array.from({ length: 9 }, (_, i) => along.map((t): Vector2 => [i / 8, t])), ...Array.from({ length: 6 }, (_, i) => along.map((t): Vector2 => [t, i / 5]))].flat();
  const few: Glance["data"] = Reflect.construct(data.constructor, [wide * spots.length]);
  spots.forEach(([x, y], i) => {
    const at = min(height - 1, floor(y * height)) * width + min(width - 1, floor(x * width));
    for (let k = 0; k < wide; k++) few[wide * i + k] = data[wide * at + k];
  });
  const tones = pixelsAs({ width: spots.length, height: 1, data: few }, "r8"), points = spots.map((at, i) => place(at, tones[i] / 255));
  return Array.from({ length: spots.length / along.length }, (_, i) => gp.trail(points.slice(along.length * i, along.length * (i + 1)))).join("");
}
