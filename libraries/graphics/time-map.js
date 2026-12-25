import { glance, gp, input, instruments, light, number, texture, ui } from "@gemma/core";
import { grip, pin } from "./board.js";
import { budget, pass } from "./pass.js";

const { ceil, floor, hypot, log, max, min } = Math;
const most = 120, group = 14;
const strides = { rgba16f: 8, r8: 1 };

const deep = `fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image0, vec2i(at), 0);
  return vec4f(c.a * saturate(brightnessOf(vec4f(displayRGB(c.rgb / max(c.a, 1e-5)), 1))), 0, 0, 1);
}`;
const codes = new Map();
function codeOf(count, first, last) {
  const key = [count, first, last].join();
  if (!codes.has(key)) {
    const seen = i => `textureSampleLevel(image${i + 2}, smoothly, uv, 0.0)`;
    const steps = Array.from({ length: count - 1 }, (_, i) => `
  if (ago <= settings.ages[${i}].y) { return ${seen(i)}; }
  if (ago < settings.ages[${i + 1}].x) { return mix(${seen(i)}, ${seen(i + 1)}, (ago - settings.ages[${i}].y) / (settings.ages[${i + 1}].x - settings.ages[${i}].y)); }`);
    codes.set(key, `fn draw(at: vec2f) -> vec4f {
  let uv = at / settings.size;
  let ago = settings.span * textureSampleLevel(image1, smoothly, uv, 0.0).r;
  ${first ? "" : "if (ago <= settings.ages[0].y) { return textureLoad(image0, vec2i(at), 0); }"}
  ${last ? "" : `if (ago > settings.ages[${count - 1}].y) { return vec4f(0); }`}${steps.join("")}
  return ${seen(count - 1)};
}`);
  }
  return codes.get(key);
}

const depths = new WeakMap();
function depthOf(map) {
  const { width, height } = map.texture;
  if (!depths.has(map)) depths.set(map, pass({ width, height, images: [map], code: deep }));
  return depths.get(map);
}

function cut(shelf, map, span, tick) {
  const { width, height } = shelf[0].image.texture, ages = shelf.map(({ from, until }) => [tick - (until ?? tick), tick - from]);
  let image = null;
  for (let i = 0; i === 0 || i < shelf.length - 1; i += group - 1) {
    const part = shelf.slice(i, i + group), last = i + group >= shelf.length;
    image = pass({ width, height, images: [image, depthOf(map), ...part.map(({ image }) => image)], code: codeOf(part.length, i === 0, last),
      settings: { size: [width, height], span, ages: ages.slice(i, i + group) } });
  }
  return image;
}

const wishes = { tick: -1, all: 0, now: 0 };
function roomFor({ texture: { width, height, format } }, span, tick) {
  const wish = min(most, ceil(span) + 2), bytes = width * height * (strides[format] ?? 4);
  if (tick !== wishes.tick) Object.assign(wishes, { tick, all: wishes.now, now: 0 });
  wishes.now += wish * bytes;
  return max(3, floor(wish * min(1, budget.card / 2 / max(wishes.all, wishes.now))));
}

function shelve([last, ...older], image, tick, gap, span, room) {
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

function sheets(shelf, tick, span) {
  const step = span / 6, marks = [];
  for (let mark = floor(tick / step) * step; tick - mark <= span; mark -= step)
    marks.push({ age: (tick - mark) / span, image: shelf.find(({ from }) => from <= mark)?.image ?? null });
  return marks;
}

const well = { width: 214, height: 172 }, gap = 6, width = 2 * well.width + gap;
const box = { left: 13, bottom: well.height - 27, width: 122, height: 88 }, way = [64, -50], ahead = way.map(n => n / hypot(...way));
function time(seconds) {
  const { text, unit } = instruments.formatNumber("duration", seconds < 60 ? Number(seconds.toPrecision(3)) : seconds);
  return `${text} ${unit}`.trim();
}
const share = length => min(1, log(1 + 20 * max(0, length)) / log(201));

export default {
  name: "Time Map",
  description: "Show every pixel of a picture as it was a while ago. The brighter the map, the longer ago",
  tags: ["time machine", "time displacement", "slit scan", "time warp", "echo", "history", "temporal", "delay", "rolling shutter", "time slice"],
  accent: "#ffbc73",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7.5 5V2H16V10.5H13M4.7 8V5H13V13.3H10.5" stroke-opacity=".55"/><path d="M2 8H10.3V16H2Z" fill="currentColor" fill-opacity=".35"/><path d="M2 14C6 14 7 9.5 10.3 9.5"/>
  </svg>`,
  stateful: true,
  inputs: {
    image: [texture(), "The moving picture whose past is shown."],
    map: [texture(), "How long ago each pixel is shown: black is now, white the longest ago."],
    duration: input(number(), 1, "How long ago the white parts are shown, in seconds."),
  },
  outputs: { image: [texture(), "The picture put together from different moments."] },
  execute({ inputs: { image, map, duration }, tick, simulationHz, previous, saveState, report, rest }) {
    if (!image) return null;
    const span = max(0, duration ?? 0) * simulationHz, room = roomFor(image, span, tick), every = max(1, ceil(span / (room - 2)));
    const kept = shelve(previous?.state ?? [], image, tick, every, span, room);
    saveState(kept);
    if (!map || duration === null) return null;
    const shelf = kept[0].until === null ? kept : [{ image, from: tick, until: null }, ...kept];
    report({ kept: kept.length, every: every / simulationHz, sheets: span ? sheets(shelf, tick, span) : [] });
    if (shelf.length > 1 && span) return { image: cut(shelf, map, span, tick) };
    if (tick - shelf[0].from >= span) rest();
    return { image };
  },
  actions: {
    stretch({ start: { duration }, dx, dy, moved }) {
      const long = hypot(...way), part = pull => max(0, min(1, share(duration) + pull / long));
      return { duration: moved(duration, (dx * way[0] + dy * way[1]) / long, pull => (201 ** part(pull) - 1) / 20) };
    },
  },
  display(context) {
    const { ports, output, report } = context, image = ports.image.value, map = ports.map.value, result = output("image");
    const duration = instruments.sample(context, "duration"), locked = ports.duration.connected, fault = instruments.faultOf(result);
    const shown = image && map && duration !== null && report, part = shown && share(duration);
    const scale = shown && min(box.width / image.texture.width, box.height / image.texture.height);
    const [w, h] = shown ? [image.texture.width, image.texture.height].map(n => max(1, n * scale)) : [0, 0];
    const back = age => [box.left + age * part * way[0], box.bottom - h + age * part * way[1]];
    const corner = age => back(age).map((n, i) => n + [w, h][i]), knob = shown && corner(1);
    const face = instruments.face(width, well.height, p => {
      const { amber, dim, ivory, low, mint } = instruments, second = well.width + gap;
      p.well(0, 0, well.width, well.height);
      p.well(second, 0, well.width, well.height);
      if (result) p.picture(result, second + 6, 6, well.width - 12, well.height - 12, { backed: true });
      else p.note("—", { x: second + well.width / 2, room: well.width });
      if (!shown) return p.note("—", { x: well.width / 2, room: well.width });
      for (const { age, image } of [...report.sheets].reverse()) {
        if (image) p.draw.image(image, ...back(age), w, h, { opacity: 0.6 });
        p.draw.rect(...back(age), w, h, { stroke: image ? "#0b1013" : dim, strokeWidth: 1 });
      }
      p.draw.image(image, ...back(0), w, h, { opacity: 0.6 });
      p.draw.rect(...back(0), w, h, { stroke: ivory, strokeWidth: 1.2 });
      const net = lines(map, ([x, y], age) => back(age).map((n, i) => n + [x * w, y * h][i]));
      p.path(net, "#0b1013a0", 3);
      p.path(net, mint, 1.2);
      const color = locked ? low : amber, far = part * hypot(...way), aside = (along, out) => corner(0).map((n, i) => n + ahead[i] * along + [-ahead[1], ahead[0]][i] * out);
      for (const along of [0, far]) p.line(...aside(along, 3), ...aside(along, 10.5), color, 1.2);
      p.span(aside(0, 8), aside(far, 8), color);
      pin(p, knob, { locked, dot: amber });
      p.text(12, well.height - 9, `${report.kept} ${report.kept === 1 ? "picture" : "pictures"}, every ${time(report.every)}`, low, 11, "start", well.width - 24);
    });
    return [
      instruments.mount(fault ? instruments.picturePanel(null, { width, height: well.height, fault })
        : ui.fixed(width, well.height, face.children(shown && !locked ? [grip(knob, "stretch", 13)] : [])),
      { image: 56, map: 116 }, { image: well.height / 2 }),
      ui.number("duration", { format: "duration", min: 0 }),
    ];
  },
};

function lines(map, place) {
  const seen = glance(map);
  if (!seen) return "M0 0";
  const level = (x, y) => {
    const at = 4 * (min(seen.height - 1, floor(y * seen.height)) * seen.width + min(seen.width - 1, floor(x * seen.width)));
    return light.brightness(seen.data[at], seen.data[at + 1], seen.data[at + 2]) / 255 * seen.data[at + 3] / 255;
  };
  const line = spot => gp.trail(Array.from({ length: 33 }, (_, i) => {
    const at = spot(i / 32);
    return place(at, level(...at));
  }));
  return [...Array.from({ length: 9 }, (_, i) => line(t => [i / 8, t])), ...Array.from({ length: 6 }, (_, i) => line(t => [t, i / 5]))].join("");
}
