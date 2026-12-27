import { createSound, input, node, number, output, sound, typeOf } from "@gemma/core";
import { canvas, field, moved, plate, row, steady, type Look } from "@gemma/ui";
import { clamp } from "@gemma/core/internal.ts";
import { rough, seconds, viewOf } from "./timeline.ts";

const height = 118, plan = { width: 124, middle: height / 2, least: 22, most: 98 }, fade = { width: 164, rim: 13, top: 13, foot: height - 24 };
const smallest = 1, largest = 80, briefest = 0.05, longest = 60, speed = 343, shades = 10;
const span = fade.width - 2 * fade.rim, tall = fade.foot - fade.top;
const { log, max, min } = Math;
const part = (size: number) => log(size / smallest) / log(largest / smallest);
const sizeAt = (t: number) => smallest * (largest / smallest) ** clamp(t);

const source = [0.24, 0.7];

function rays(size: number, decay: number, side: number, left: number, top: number) {
  const paths = Array<string>(shades).fill(""), reach = speed * decay / (3 * size);
  let [x, y, vx, vy, gone] = [...source, 0.83, 0.557, 0];
  for (let i = 0; i < 90 && gone < reach; i++) {
    const t = min(vx > 0 ? (1 - x) / vx : -x / vx, vy > 0 ? (1 - y) / vy : -y / vy), shade = Math.floor(shades * gone / reach);
    const [nx, ny] = [x + vx * t, y + vy * t];
    paths[shade] += `M${(left + x * side).toFixed(1)} ${(top + y * side).toFixed(1)}L${(left + nx * side).toFixed(1)} ${(top + ny * side).toFixed(1)}`;
    if (nx < 1e-6 || nx > 1 - 1e-6) vx = -vx;
    if (ny < 1e-6 || ny > 1 - 1e-6) vy = -vy;
    [x, y, gone] = [nx, ny, gone + t];
  }
  return paths;
}

function hall(size: number | null, decay: number | null, sounding: boolean) {
  const color = sounding ? "cable" : "quiet", range = plan.most - plan.least;
  return canvas(plan.width, height, p => {
    const from = part(size ?? smallest), grip = { cursor: "ew-resize", onDrag: {
      size: ({ dx }) => dx ? Number(sizeAt(moved(from, dx, 2 / range)).toPrecision(4)) : undefined,
    } } satisfies Look;
    p.rect(0, 0, plan.width, height, { fill: "glass", ...grip });
    if (size === null) return void p.show(null, 0, 0, plan.width, height);
    const side = plan.least + range * from, x = (plan.width - side) / 2, y = plan.middle - side / 2;
    p.rect(x, y, side, side, { stroke: "quiet", width: 1.6 });
    if (decay !== null) rays(size, decay, side, x, y).forEach((d, i) => {
      if (d) p.path(d, { stroke: color, opacity: 0.9 * (1 - i / shades) ** 2, width: 1.1 });
    });
    p.circle(x + source[0] * side, y + source[1] * side, 2.6, color);
    p.rect(x + side - 4, y, 8, side, { radius: 3, fill: "handle", color: "hand", ...grip });
  });
}

function tail(decay: number | null, sounding: boolean) {
  const { width, rim, top, foot } = fade, view = steady(viewOf(decay ?? 0, 4));
  const grip = { cursor: "ew-resize", onDrag: {
    decay: ({ dx }) => decay === null ? undefined : moved(decay, dx, view / span, { min: briefest, max: min(longest, view) }),
  } } satisfies Look;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", ...grip });
    seconds(p, rim, foot, span, view);
    if (decay === null) return;
    const end = span * decay / view;
    let bars = `M${rim} ${foot - 1}V${top}`;
    for (let i = 1; 3 * i < end; i++) bars += `M${rim + 3 * i} ${foot - 1}v${(-max(1, tall * (1 - 3 * i / end) * (0.45 + 0.55 * rough(i)))).toFixed(1)}`;
    p.path(bars, { stroke: sounding ? "cable" : "quiet", width: 1.7 });
    p.path([[rim, top], [rim + end, foot]], { stroke: typeOf("decay") ? "cable" : "hand", width: 1.2 });
    p.circle(rim + end, foot - 2, 7, { fill: "handle", color: "hand", ...grip });
  });
}

export default node({
  name: "Room", accent: "#f0a35e",
  description: "A sound as it is heard in a room, from a small chamber to a cathedral",
  tags: ["audio", "reverb", "reverberation", "hall", "church", "cathedral", "chamber", "plate", "space", "ambience", "echo", "effect"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2h14v14H2ZM5 12l5.5-10L16 9l-6 7L2 8"/>
  </svg>`,
  inputs: {
    sound: input(sound(), null, "The sound to put in the room."),
    size: input(number({ min: smallest, max: largest, unit: "m" }), 12, "How large the room is, in meters."),
    decay: input(number({ min: briefest, max: longest, unit: "s" }), 1.5, "How long the sound lingers, in seconds."),
  },
  outputs: { sound: output(sound(), "The sound as heard in the room.") },
  execute({ sound, size, decay }) {
    if (!typeOf("sound") || size === null || decay === null) return null;
    return { sound: createSound("room", { from: createSound("mix", { from: sound }), size, duration: decay }) };
  },
  display: ({ sound, size, decay }) => plate(
    row(hall(size, decay, sound !== null), tail(decay, sound !== null)).ports({ input: "sound", output: "sound" }),
    field("size", { step: 1 }), field("decay"),
  ),
});
