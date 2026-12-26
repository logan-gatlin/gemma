import { clamp, createSound, gp, input, instruments, node, number, output, sound, ui } from "@gemma/core";
import { rough, seconds, viewOf } from "./timeline.ts";

const height = 118, plan = { width: 124, middle: height / 2, least: 22, most: 98 }, fade = { width: 164, rim: 13, top: 13, foot: height - 24 };
const smallest = 1, largest = 80, briefest = 0.05, longest = 60, speed = 343, shades = 10;
const span = fade.width - 2 * fade.rim, tall = fade.foot - fade.top;
const { log, max, min } = Math;
const part = (size: number) => log(clamp(size, smallest, largest) / smallest) / log(largest / smallest);
const sizeAt = (t: number) => smallest * (largest / smallest) ** clamp(t);

function rays(size: number, duration: number, side: number) {
  const paths = Array<string>(shades).fill(""), scale = side / size, reach = speed * duration / 3;
  let [x, y, vx, vy, gone] = [0.24, 0.7, 0.83, 0.557, 0];
  for (let i = 0; i < 90 && gone < reach; i++) {
    const t = min(vx > 0 ? (1 - x) / vx : -x / vx, vy > 0 ? (1 - y) / vy : -y / vy), shade = Math.floor(shades * gone / reach);
    const [nx, ny] = [x + vx * t, y + vy * t];
    paths[shade] += `M${(x * side).toFixed(1)} ${(y * side).toFixed(1)}L${(nx * side).toFixed(1)} ${(ny * side).toFixed(1)}`;
    if (nx < 1e-6 || nx > 1 - 1e-6) vx = -vx;
    if (ny < 1e-6 || ny > 1 - 1e-6) vy = -vy;
    [x, y, gone] = [nx, ny, gone + t * side / scale];
  }
  return paths;
}

function hall(size: number | null, duration: number | null, free: boolean, sounding: boolean) {
  const { mint, amber, low, glass } = instruments, color = sounding ? mint : low;
  return instruments.face(plan.width, height, p => {
    p.well(0, 0, plan.width, height);
    if (size === null) return void p.note("—");
    const side = plan.least + (plan.most - plan.least) * part(size), x = (plan.width - side) / 2, y = plan.middle - side / 2;
    p.draw.rect(x, y, side, side, { fill: glass, stroke: low, strokeWidth: 1.6 });
    if (duration !== null) rays(size, duration, side).forEach((d, i) => {
      if (d) p.draw.path(d.replace(/([ML])([\d.]+) ([\d.]+)/g, (_, mark: string, a: string, b: string) => `${mark}${x + Number(a)} ${y + Number(b)}`),
        { stroke: gp.fade(color, 0.9 * (1 - i / shades) ** 2), strokeWidth: 1.1 });
    });
    p.draw.circle(x + 0.24 * side, y + 0.7 * side, 2.6, { fill: color });
    p.line(x + side, y, x + side, y + side, free ? amber : mint, 2.6);
  });
}

function tail(duration: number | null, free: boolean, sounding: boolean) {
  const { mint, amber, low } = instruments, { width, rim, top, foot } = fade;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    const view = viewOf(duration ?? 0, 4);
    seconds(p, rim, foot, span, view);
    if (duration === null) return;
    const end = span * duration / view;
    let bars = `M${rim} ${foot - 1}V${top}`;
    for (let i = 1; 3 * i < end; i++) bars += `M${rim + 3 * i} ${foot - 1}v${(-max(1, tall * (1 - 3 * i / end) * (0.45 + 0.55 * rough(i)))).toFixed(1)}`;
    p.draw.path(bars, { stroke: sounding ? mint : low, strokeWidth: 1.7 });
    const hand = free ? amber : mint;
    p.line(rim, top, rim + end, foot, hand, 1.2);
    p.draw.path(`M${rim + end - 4.5} ${foot - 8}h9l-4.5 8Z`, { fill: hand });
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
    size: input(number(), 12, "How large the room is, in meters."),
    duration: input(number(), 1.5, "How long the sound lingers, in seconds."),
  },
  outputs: { sound: output(sound(), "The sound as heard in the room.") },
  execute({ inputs: { sound, size, duration }, connected }) {
    if (!connected.includes("sound") || size === null || duration === null) return null;
    return { sound: createSound("room", {
      from: createSound("mix", { from: sound }), size: clamp(size, smallest, largest), duration: clamp(duration, briefest, longest),
    }) };
  },
  actions: {
    wall({ start, dx, moved }) {
      if (start.size === null) return {};
      const from = part(start.size);
      return { size: moved(start.size, dx, way => sizeAt(from + 2 * way / (plan.most - plan.least))) };
    },
    end({ start, dx, moved }) {
      if (start.duration === null) return {};
      const view = viewOf(start.duration, 4);
      return { duration: moved(start.duration, dx, view / span, { min: briefest, max: view }) };
    },
  },
  display(context) {
    const { ports } = context, sounding = ports.sound.value !== null, free = (key: "size" | "duration") => !ports[key].connected;
    const [size, duration] = ([["size", smallest, largest], ["duration", briefest, longest]] as const).map(([key, from, to]) => {
      const value = instruments.sample(context, key);
      return value === null ? null : clamp(value, from, to);
    });
    const left = hall(size, duration, free("size"), sounding).cursor("ew-resize").onDrag(free("size") && ui.action("wall"));
    const right = tail(duration, free("duration"), sounding).cursor("ew-resize").onDrag(free("duration") && ui.action("end"));
    return [
      ui.ports(ui.row([ui.fixed(plan.width, height, left), ui.fixed(fade.width, height, right)], { gap: "joined" }), { input: "sound", output: "sound" }),
      ui.number("size", { unit: "m", min: smallest, max: largest, step: 1 }),
      ui.number("duration", { format: "duration", min: briefest, max: longest }),
    ];
  },
});
