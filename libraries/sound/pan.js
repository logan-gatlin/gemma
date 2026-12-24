import { createSound, gp, input, instruments, number, sound, ui } from "@gemma/core";

const width = 264, height = 124, ear = { x: width / 2, y: height - 26, r: 19 }, reach = 82;
const { asin, cos, max, min, PI, sin, SQRT2 } = Math;
const within = n => max(-1, min(1, n));

function gains(position) {
  const far = SQRT2 * sin(PI / 4 * (1 - Math.abs(position))), near = SQRT2 * cos(PI / 4 * (1 - Math.abs(position)));
  return position < 0 ? [near, far] : [far, near];
}

function scene(position, free, sounding) {
  const { mint, amber, low, grid, glass } = instruments, { x, y, r } = ear, color = sounding ? mint : low;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.path(`M${x - reach} ${y}A${reach} ${reach} 0 0 1 ${x + reach} ${y}`, grid, 1.4);
    p.line(x, y - reach - 4, x, y - reach + 4, grid, 1.4);
    const levels = position === null ? [0, 0] : gains(position), angle = PI / 2 * (position ?? 0);
    const at = [x + reach * sin(angle), y - reach * cos(angle)];
    levels.forEach((level, side) => {
      const sign = side ? 1 : -1, share = level / SQRT2;
      if (position !== null) p.line(...at, x + sign * (r + 3), y - 2, gp.fade(color, 0.1 + 0.75 * share), 1 + 1.6 * share);
      for (let i = 0; i < 3; i++) {
        const out = r + 9 + 6 * i, lit = share > (i + 0.5) / 3.2;
        p.path(`M${x + sign * out * cos(0.5)} ${y - out * sin(0.5)}A${out} ${out} 0 0 ${side} ${x + sign * out * cos(0.5)} ${y + out * sin(0.5)}`, lit ? color : grid, 2);
      }
    });
    p.draw.circle(x, y, r, { fill: gp.linear("#8d979a", "#4a5458") });
    p.draw.path(`M${x - 5} ${y - r + 1.5}L${x} ${y - r - 6}L${x + 5} ${y - r + 1.5}Z`, { fill: "#8d979a" });
    for (const sign of [-1, 1]) p.draw.rect(x + sign * (r + 0.5) - 2.5, y - 6, 5, 12, { radius: 2.5, fill: "#b7c1c3" });
    if (position === null) return;
    p.draw.circle(...at, 7.5, { fill: glass });
    p.draw.circle(...at, 5.6, { fill: free ? amber : low });
  });
}

export default {
  name: "Pan", accent: "#f0a35e",
  description: "Move a sound to the left or the right",
  tags: ["audio", "panorama", "stereo", "balance", "left", "right", "position", "place", "side", "spread"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 9h15M4.5 6l-3 3 3 3M13.5 6l3 3-3 3"/><circle cx="9" cy="9" r="2.2" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: { sound: sound(), position: input(number(), 0) },
  outputs: { sound: sound() },
  execute: ({ inputs: { sound, position } }) =>
    sound === null || position === null ? null : { sound: createSound("pan", { from: sound, position: within(position) }) },
  actions: {
    swing({ start, dx, shift }) {
      if (!dx) return {};
      const place = sin(PI / 2 * within(start.position)) + dx * width / reach * (shift ? 0.1 : 1), position = asin(within(place)) * 2 / PI;
      return { position: Math.abs(position) < 0.02 && !shift ? 0 : Number(position.toFixed(2)) };
    },
  },
  display(context) {
    const { ports } = context, held = instruments.sample(context, "position"), free = !ports.position.connected;
    const face = scene(held === null ? null : within(held), free, ports.sound.value !== null);
    if (free) face.cursor("ew-resize").onDrag(ui.action("swing"));
    return [
      instruments.mount(ui.fixed(width, height, face), { sound: height / 2 }, { sound: height / 2 }),
      ui.number("position", { min: -1, max: 1, step: 0.01 }),
    ];
  },
};
