import { gp, input, instruments, node, number, output, texture, ui, vector, type Picture, type Tools, type Vector2 } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { pin } from "./board.ts";
import { heads, polar } from "./ring.ts";
import { smearer } from "./smear.ts";

const { abs, atan2, cos, hypot, log, max, min, PI, round, sin } = Math, degrees = 180 / PI;
const swirl = smearer(`input center: vec2f;
input spin: f32;
input zoom: f32;
fn moved(at: vec2f, t: f32) -> vec2f {
  let angle = t * spin;
  let p = (at - center) * exp(t * zoom);
  return center + vec2f(p.x * cos(angle) + p.y * sin(angle), p.y * cos(angle) - p.x * sin(angle));
}
`);
const face = { width: 266, height: 166 }, rest = 44, frameOf = ({ texture }: Picture) => gp.fit(texture, face, 5);

function stage(image: Picture, position: Vector2, spin: number, zoom: number) {
  const middle = gp.within(frameOf(image).at(position), face, 9), side = middle[0] > face.width * 0.62 ? -1 : 1;
  const at = (angle: number, reach: number): Vector2 => [middle[0] + side * reach * cos(angle), middle[1] - side * reach * sin(angle)];
  const long = rest * (1 + zoom), angle = spin / degrees;
  return { middle, side, at, long, angle, start: at(0, rest), knob: at(angle, long) };
}

export default node({
  name: "Radial Blur",
  description: "Smear a picture around a point, spinning or zooming",
  tags: ["spin blur", "zoom blur", "rotation blur", "circular blur", "wheel", "swirl", "warp speed", "crash zoom", "rays", "cc radial blur", "speed", "fast", "flying"],
  accent: "#8ec5ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <circle cx="9" cy="9" r="1.7" fill="currentColor" stroke="none"/><path d="M4.8 9A4.2 4.2 0 0 1 9 4.8M13.2 9A4.2 4.2 0 0 1 9 13.2" stroke-opacity=".6"/><path d="M9 1.6A7.4 7.4 0 0 1 16.4 9M9 16.4A7.4 7.4 0 0 1 1.6 9"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to smear."),
    position: input(vector(2, { unit: "px" }), [0, 0], "The point it smears around, in pixels right of and above the middle."),
    spin: input(number({ unit: "°" }), 15, "How far it turns while it smears, in degrees."),
    zoom: input(number({ min: 0, unit: "%" }), 0, "How far it grows while it smears."),
  },
  outputs: { image: output(texture(), "The smeared picture.") },
  execute({ inputs }) {
    if (!filled(inputs)) return null;
    const { image, position, spin, zoom } = inputs, { width, height } = image.texture, angle = spin / degrees, grown = log(1 + zoom);
    const [x, y] = position, far = hypot(width / 2 + abs(x), height / 2 + abs(y));
    return { image: swirl(image, far * hypot(angle, grown), { center: [width / 2 + x, height / 2 - y], spin: angle, zoom: grown }) };
  },
  actions: {
    move({ start: { image, position }, dx, dy, moved }) {
      if (!image || !position) return {};
      const unit = 1 / frameOf(image).scale;
      return { position: [moved(position[0], dx, unit, { stops: [0] }), moved(position[1], -dy, unit, { stops: [0] })] };
    },
    pull({ config, start, dx, dy, moved, turned }) {
      if (!filled(start) || !dx && !dy) return {};
      const { image, position, spin, zoom } = start, { side, long, angle } = stage(image, position, spin, zoom);
      const old: Vector2 = [long * cos(angle), long * sin(angle)], way = polar(old, [old[0] + side * dx, old[1] - side * dy]);
      return {
        ...way.angle && { spin: turned(spin + way.angle * degrees, config.spin) },
        zoom: moved(zoom, way.grown, 1 / rest, { stops: [0], min: 0 }),
      };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value, now = instruments.samples(context, ["position", "spin", "zoom"]);
    const shown = image && filled(now) && stage(image, now.position, now.spin, now.zoom), { amber, ivory, mint } = instruments;
    const still = ports.position.connected, locked = ports.spin.connected && ports.zoom.connected;
    const handle = shown ? {
      paint(p: Tools) {
        const { middle, side, at, long, angle, start, knob } = shown, turns = min(2 * PI, abs(angle)), way = angle < 0 ? -1 : 1, count = max(2, round(turns * 12));
        const arc = turns > 0.02 ? gp.trail(Array.from({ length: count + 1 }, (_, i) => at(way * turns * i / count, long))) : "";
        p.guide(gp.trail([middle, start]), ivory + "90", 1.2);
        p.guide(arc + gp.trail([middle, knob]), locked ? mint : amber, 2);
        heads(p, knob, atan2(-side * sin(angle), side * cos(angle)), !ports.zoom.connected, !ports.spin.connected);
        pin(p, middle, { r: 6, locked: still, cross: true });
        pin(p, knob, { locked, dot: amber });
      },
      grips: [instruments.grip(shown.middle, !still && "move"), instruments.grip(shown.knob, !locked && "pull")],
    } : {};
    return [
      ui.ports(instruments.picturePanel(outputs.image, { ...face, ...handle }), { input: "image", output: "image" }),
      ui.vector("position", ["X", "Y"], { step: 1 }),
      ui.number("spin", { step: 1 }),
      ui.number("zoom"),
    ];
  },
});
