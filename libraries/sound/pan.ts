import { clamp, createSound, gp, input, instruments, node, number, output, sound, ui, type Vector2 } from "@gemma/core";

const width = 264, height = 124, ear = { x: width / 2, y: height - 26, r: 19 }, reach = 82;
const { asin, cos, PI, sin, SQRT2 } = Math;

function gains(position: number) {
  const far = SQRT2 * sin(PI / 4 * (1 - Math.abs(position))), near = SQRT2 * cos(PI / 4 * (1 - Math.abs(position)));
  return position < 0 ? [near, far] : [far, near];
}

function scene(position: number | null, free: boolean, sounding: boolean) {
  const { mint, amber, low, grid } = instruments, { x, y, r } = ear, color = sounding ? mint : low;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.path(`M${x - reach} ${y}A${reach} ${reach} 0 0 1 ${x + reach} ${y}`, grid, 1.4);
    p.line(x, y - reach - 4, x, y - reach + 4, grid, 1.4);
    const levels = position === null ? [0, 0] : gains(position), angle = PI / 2 * (position ?? 0);
    const at: Vector2 = [x + reach * sin(angle), y - reach * cos(angle)];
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
    if (position !== null) p.bead(...at, 7.5, !free, amber);
  });
}

export default node({
  name: "Pan", accent: "#f0a35e",
  description: "Move a sound to the left or the right",
  tags: ["audio", "panorama", "stereo", "balance", "left", "right", "position", "place", "side", "spread"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 9h15M4.5 6l-3 3 3 3M13.5 6l3 3-3 3"/><circle cx="9" cy="9" r="2.2" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    sound: input(sound(), null, "The sound to move."),
    pan: input(number(), 0, "Where it is heard, from -1 for left to 1 for right."),
  },
  outputs: { sound: output(sound(), "The sound at its new place.") },
  execute: ({ inputs: { sound, pan } }) =>
    sound === null || pan === null ? null : { sound: createSound("pan", { from: sound, position: clamp(pan, -1, 1) }) },
  actions: {
    swing({ start, dx, moved }) {
      if (start.pan === null) return {};
      const from = sin(PI / 2 * clamp(start.pan, -1, 1));
      return { pan: moved(start.pan, dx, way => asin(clamp(from + way / reach, -1, 1)) * 2 / PI, { stops: [0] }) };
    },
  },
  display(context) {
    const { ports } = context, held = instruments.sample(context, "pan"), free = !ports.pan.connected;
    const face = scene(held === null ? null : clamp(held, -1, 1), free, ports.sound.value !== null);
    return [
      instruments.mount(ui.fixed(width, height, face.cursor("ew-resize").onDrag(free && ui.action("swing"))), { sound: height / 2 }, { sound: height / 2 }),
      ui.number("pan", { min: -1, max: 1, step: 0.01 }),
    ];
  },
});
