import { all, gp, type Pull, type Vector2, type Picture, type Pixels, type Degrees, type Percent } from "@gemma/core";
import { filled, plugged } from "@gemma/core/internal.ts";
import { field, moved, plate } from "@gemma/ui";
import { grip, guide, polar, preview } from "./ring.ts";
import { smearer } from "./smear.ts";

const { abs, cos, hypot, log, max, min, PI, round, sin } = Math, degrees = 180 / PI;
const swirl = smearer(`input center: vec2f;
input spin: f32;
input zoom: f32;
fn moved(at: vec2f, t: f32) -> vec2f {
  let angle = t * spin;
  let p = (at - center) * exp(t * zoom);
  return center + vec2f(p.x * cos(angle) + p.y * sin(angle), p.y * cos(angle) - p.x * sin(angle));
}
`);
const size = { width: 266, height: 166 }, rest = 44;

type Row = {
  /** The picture to smear. */
  image: Picture | null;
  /** The point it smears around, in pixels right of and above the middle. */
  position: readonly [Pixels, Pixels] | null;
  /** How far it turns while it smears, in degrees. */
  spin: Degrees | null;
  /** How far it grows while it smears. */
  zoom: Percent<0> | null;
};

type Result = {
  /** The smeared picture. */
  image: Picture | null;
};

export default class RadialBlur {
  static meta = {
    name: "Radial Blur",
    description: "Smear a picture around a point, spinning or zooming",
    tags: ["spin blur", "zoom blur", "rotation blur", "circular blur", "wheel", "swirl", "warp speed", "crash zoom", "rays", "cc radial blur", "speed", "fast", "flying"],
    accent: "#8ec5ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="9" cy="9" r="1.7" fill="currentColor" stroke="none"/><path d="M4.8 9A4.2 4.2 0 0 1 9 4.8M13.2 9A4.2 4.2 0 0 1 9 13.2" stroke-opacity=".6"/><path d="M9 1.6A7.4 7.4 0 0 1 16.4 9M9 16.4A7.4 7.4 0 0 1 1.6 9"/>
    </svg>`,
  };
  position: readonly [Pixels, Pixels] = [0, 0];
  spin: Degrees = 15;
  zoom: Percent<0> = 0;

  execute(given: readonly Row[]): Result[] {
    return given.map(row => {
      if (!filled(row)) return { image: null };
      const { image, position, spin, zoom } = row, { width, height } = image, angle = spin / degrees, grown = log(1 + zoom);
      const [x, y] = position, far = hypot(width / 2 + abs(x), height / 2 + abs(y));
      return { image: swirl(image, far * hypot(angle, grown), { center: [width / 2 + x, height / 2 - y], spin: angle, zoom: grown }) };
    });
  }

  display({ position, spin, zoom }: Row) {
    const { outputs, index } = all<RadialBlur>(), { image } = outputs[index] ?? {};
    const face = preview(image, (p, frame) => {
      if (!position || spin === null || zoom === null) return;
      const center = gp.within(frame.at(position), size, 13), [x, y] = center;
      const long = rest * (1 + zoom), angle = spin % 360 / degrees, unit = 1 / frame.scale;
      const at = (a: number, r = long): Vector2 => [x + r * cos(a), y - r * sin(a)];
      const turns = min(360, abs(spin)) / degrees, count = max(2, round(turns * 12)), way = spin < 0 ? -1 : 1;
      const start = [0, -way, way, 2].map(i => (x > size.width * 0.62 ? PI : 0) + i * PI / 2).find(a => {
        const [u, v] = gp.within(at(a + angle), size, 13);
        return hypot(u - x, v - y) >= rest - 0.01;
      })!;
      const arc = turns > 0.02 ? gp.trail(Array.from({ length: count + 1 }, (_, i) => at(start + way * turns * i / count))) : "";
      const tip = gp.within(at(start + angle), size, 13), old: Vector2 = [tip[0] - x, y - tip[1]];
      p.path([center, at(start, rest)], { stroke: "#ffffff99", width: 1.2 });
      guide(p, arc + gp.trail([center, tip]), plugged("spin") && plugged("zoom"));
      const turn = ({ dx, dy }: Pull) => polar(old, [old[0] + dx, old[1] - dy]);
      grip(p, tip, ["spin", "zoom"], pull => ({
        spin: moved(spin, turn(pull).angle * degrees, 1, { stops: 45 }),
        zoom: moved(zoom, turn(pull).grown, 1 / rest, { min: 0, stops: [0] }),
      }));
      grip(p, center, "position", ({ dx, dy }) => ({ position: [moved(position[0], dx, unit, { stops: [0] }), moved(position[1], -dy, unit, { stops: [0] })] }), true);
    }, size.height).ports({ input: "image", output: "image" });
    return plate(face, field("position", { step: 1 }), field("spin", { step: 1 }), field("zoom"));
  }
}
