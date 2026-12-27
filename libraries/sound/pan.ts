import { createSound, input, node, number, output, sound, type Vector2 } from "@gemma/core";
import { canvas, field, moved, plate, type Look } from "@gemma/ui";

const width = 264, height = 124, ear = { x: width / 2, y: height - 26, r: 19 }, reach = 82;
const { asin, cos, PI, sin, SQRT2 } = Math;

function gains(position: number) {
  const far = SQRT2 * sin(PI / 4 * (1 - Math.abs(position))), near = SQRT2 * cos(PI / 4 * (1 - Math.abs(position)));
  return position < 0 ? [near, far] : [far, near];
}

function scene(position: number | null, sounding: boolean) {
  const { x, y, r } = ear, color = sounding ? "cable" : "quiet";
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.path(`M${x - reach} ${y}a${reach} ${reach} 0 0 1 ${2 * reach} 0M${x} ${y - reach - 4}v8`, { stroke: "faint", width: 1.4 });
    if (position === null) return void p.show(null, 0, 0, width, height);
    const angle = PI / 2 * position, at: Vector2 = [x + reach * sin(angle), y - reach * cos(angle)];
    gains(position).forEach((level, side) => {
      const sign = side ? 1 : -1, share = level / SQRT2;
      p.path([at, [x + sign * (r + 3), y - 2]], { stroke: color, opacity: 0.1 + 0.75 * share, width: 1 + 1.6 * share });
      for (let i = 0; i < 3; i++) {
        const out = r + 9 + 6 * i, lit = share > (i + 0.5) / 3.2;
        p.path(`M${x + sign * out * cos(0.5)} ${y - out * sin(0.5)}a${out} ${out} 0 0 ${side} 0 ${2 * out * sin(0.5)}`, { stroke: lit ? color : "faint", width: 2 });
      }
      p.rect(x + sign * (r + 0.5) - 2.5, y - 6, 5, 12, { radius: 2.5, fill: "steel" });
    });
    p.path(`M${x - 5} ${y - r + 2}l5 -8l5 8Z`, "#8d979a");
    p.circle(x, y, r, ["#8d979a", "#4a5458"]);
    const grip = { cursor: "ew-resize", onDrag: {
      pan: ({ dx }) => dx ? Number((asin(moved(sin(angle), dx, 1 / reach, { min: -1, max: 1, stops: [0] })) * 2 / PI).toPrecision(5)) : undefined,
    } } satisfies Look;
    p.rect(0, 0, width, height, grip);
    p.circle(...at, 8, { fill: "handle", color: "hand", ...grip });
  }).ports({ input: "sound", output: "sound" });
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
    pan: input(number({ min: -1, max: 1, step: 0.01 }), 0, "Where it is heard, from -1 for left to 1 for right."),
  },
  outputs: { sound: output(sound(), "The sound at its new place.") },
  execute: ({ sound, pan }) =>
    sound === null || pan === null ? null : { sound: createSound("pan", { from: sound, position: pan }) },
  display: ({ sound, pan }) => plate(scene(pan, sound !== null), field("pan")),
});
