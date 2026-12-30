import { rgba, type Handler, all, type Picture, type Color, type Percent } from "@gemma/core";
import { controlDrag, filled, shades } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, row, screen } from "@gemma/ui";
import { foreseePass, pass } from "./shading.ts";

const code = `input image: texture;
input shadows: vec3f;
input middle: vec3f;
input highlights: vec3f;
input levels: vec3f;
const light = vec3f(0.2126, 0.7152, 0.0722);
fn tint(color: vec3f) -> vec3f {
  let pure = color / max(max(color.r, max(color.g, color.b)), 1e-5);
  return select(vec3f(0), pure - dot(pure, light), max(color.r, max(color.g, color.b)) > 0.0);
}
fn draw(at: vec2f) -> vec4f {
  let c = textureLoad(image, vec2i(at), 0);
  let seen = displayRGB(c.rgb / max(c.a, 1e-5));
  let lifted = seen + (0.35 * tint(shadows) + 0.5 * levels.x) * saturate(1.0 - seen);
  let bright = max(vec3f(0), lifted * exp2(levels.z) * (1.0 + 0.6 * tint(highlights)));
  let mapped = pow(bright, exp2(-tint(middle) - 1.5 * levels.y));
  return vec4f(linearRGB(mapped) * c.a, c.a);
}`;

const keys = ["shadows", "middle", "highlights"] as const;
const levelOf = (key: typeof keys[number]) => `${key}Level` as const, levels = keys.map(levelOf);
const side = 112, half = side / 2, reach = side * 78 / 188, tau = 2 * Math.PI, rail = 147, mid = rail / 2, run = 60;
const neutral = rgba(1, 1, 1);

type Row = {
  /** The picture to change. */
  image: Picture | null;
  /** The color to tint the dark parts with. */
  shadows: Color | null;
  /** How much brighter the dark parts get, from -1 to 1. @label Brightness */
  shadowsLevel: Percent<-1, 1> | null;
  /** The color to tint the middle parts with. */
  middle: Color | null;
  /** How much brighter the middle parts get, from -1 to 1. @label Brightness */
  middleLevel: Percent<-1, 1> | null;
  /** The color to tint the bright parts with. */
  highlights: Color | null;
  /** How much brighter the bright parts get, from -1 to 1. @label Brightness */
  highlightsLevel: Percent<-1, 1> | null;
};

type Result = {
  /** The changed picture. */
  image: Picture | null;
};

export default class ColorWheels {
  static meta = {
    name: "Color Wheels",
    description: "Tint and brighten the shadows, the middle and the highlights of a picture, each with its own wheel",
    tags: ["color grading", "grade", "color correction", "lift gamma gain", "three-way", "3-way", "tint", "teal and orange", "warm", "cool", "split toning", "film look", "lumetri", "white balance", "adjustment layer", "temperature", "colour", "color balance"],
    accent: "#ff9f80",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6">
      <circle cx="9" cy="5.3" r="3.5" stroke="#ffd27a"/><circle cx="4.8" cy="12.5" r="3.5" stroke="#6fb4ff"/><circle cx="13.2" cy="12.5" r="3.5" stroke="#ff8f6b"/>
    </svg>`,
  };
  shadows: Color = neutral;
  shadowsLevel: Percent<-1, 1> = 0;
  middle: Color = neutral;
  middleLevel: Percent<-1, 1> = 0;
  highlights: Color = neutral;
  highlightsLevel: Percent<-1, 1> = 0;

  execute(rows: readonly Row[]): Result[] {
    foreseePass(() => [code]);
    return rows.map(given => {
      if (!filled(given)) return { image: null };
      return pass(code, { image: given.image, ...Object.fromEntries(keys.map(key => [key, given[key].slice(0, 3)])), levels: levels.map(key => given[key]) });
    });
  }

  display(given: Row) {
    const { outputs, index } = all<ColorWheels>(), image = outputs[index]?.image;
    return plate(screen(image, { width: 266, height: 154 }).ports({ input: "image", output: "image" }), ...keys.map(key => {
      const level = levelOf(key), tint = given[key], value = given[level], { hue, saturation, value: brightness } = shades.split(tint ?? neutral);
      const x = reach * saturation * Math.cos(tau * hue), y = reach * saturation * Math.sin(tau * hue);
      const turn = (grip: boolean): Handler => ({ from, dx, dy }) => {
        if (grip && !dx && !dy) return;
        const u = (grip ? x : from.x - half) + dx, v = (grip ? y : half - from.y) - dy;
        const saturation = moved(0, Math.hypot(u, v), 1 / reach, { max: 1, stops: [0] });
        return { [key]: shades.join({ hue: Math.atan2(v, u) / tau, saturation, value: brightness || 1 }, tint?.[3]) };
      };
      const wheel = canvas(side, side, p => {
        p.circle(half, half, half, { fill: "wheel", cursor: "crosshair", onDrag: controlDrag(key, turn(false)) });
        if (tint) p.circle(half + x, half - y, 9.5, { fill: "handle", color: rgba(tint[0], tint[1], tint[2]), lift: 1.5, cursor: "grab", onDrag: controlDrag(key, turn(true)) });
      });
      const slide = canvas(rail, 28, p => {
        const at = mid + run * (value ?? 0), limits = { min: -1, max: 1, stops: [0] };
        p.rect(mid - run - 2, 5, 2 * run + 4, 18, "hole");
        p.rect(mid - run, 7, 2 * run, 14, ["#000000", "#ffffff", 90]);
        p.rect(0, 0, rail, 28, { cursor: "ew-resize", onDrag: controlDrag(level, ({ from, dx }) => ({ [level]: moved(0, from.x - mid + dx, 1 / run, limits) })) });
        if (value !== null) p.rect(at - 11, 0, 22, 28, { fill: "handle", cursor: "ew-resize", onDrag: controlDrag(level, ({ dx }) => ({ [level]: moved(value, dx, 1 / run, limits) })) },
          () => p.path([[at, 5], [at, 23]], { stroke: "bright", width: 3 }));
      });
      return row(wheel, column(field(key).size(rail, 34), slide, field(level).width(rail)));
    }));
  }
}
