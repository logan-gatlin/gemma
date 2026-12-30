import { all, gp, type Color, type Degrees, type Percent, type Picture, type Pixels, type Pull, type Several, type Vector2 } from "@gemma/core";
import { controlDrag, internal, loose, plugged, rowKeys, vectors } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, readout } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { grip, guide } from "./ring.ts";
import { isPicture } from "./pass.ts";
import { foreseePass, pass, type Inputs as Uniforms } from "./shading.ts";
import { extent, pixels, type Dimensions } from "./size.ts";
import { fresh, grabbed, ink, inked, ramp, ramped, opaque } from "./stops.ts";

type Shape = typeof shapes[number];
const { abs, atan2, cos, max, min, PI, round, sin } = Math, { minus, plus, times } = vectors, degrees = 180 / PI;
const shapes = ["Linear", "Radial", "Angular", "Corners"] as const, corners = ["Top left", "Top right", "Bottom right", "Bottom left"];

const along = {
  Linear: "0.5 + dot(p, way) / long",
  Radial: "length(p) / long",
  Angular: "fract(atan2(dot(p, vec2f(-way.y, way.x)), dot(p, way)) / 6.2831853)",
};
const code = (shape: Shape) => shape === "Corners" ? ink + `fn draw(at: vec2f) -> vec4f {
  let part = at / size;
  return ink(mix(mix(colorOf(0), colorOf(1), part.x), mix(colorOf(3), colorOf(2), part.x), part.y));
}` : ramped + `input position: vec2f;
input way: vec2f;
input long: f32;
fn draw(at: vec2f) -> vec4f {
  let p = fromMiddle(at) - position;
  let t = ${along[shape]};
${shape === "Angular" ? `  let round = 6.2831853 * length(p);
  let seam = 0.5 + round * select(1.0 - t, t, t < 0.5);
  let color = ramp(t, 1.0 / max(round, 1e-6));
  return ink(select(mix(ramp(0.0, 0.0), color, saturate(seam)), mix(ramp(1.0, 0.0), color, saturate(seam)), t < 0.5));` : "  return ink(ramp(t, 1.0 / long));"}
}`;

const wayOf = (rotation: number): Vector2 => [cos(rotation / degrees), sin(rotation / degrees)];
const spanOf = ([width, height]: Vector2, shape: Shape, [x, y]: Vector2) => shape === "Linear" ? abs(width * x) + abs(height * y) : min(width, height) / 2;

const face = { width: 266, height: 166 }, arm = 46;
const turn = (angle: number) => angle - 2 * PI * round(angle / (2 * PI));

type Row = {
  /** One color of the gradient. */
  color: Several<Color | null, 2>;
  /** Where each color lies from 0 to 1, instead of the handles. */
  stops?: readonly (number | null)[] | null;
  /** Where the middle lies, in pixels right of and above the middle of the picture. */
  position: readonly [Pixels, Pixels] | null;
  /** How far the gradient is turned, in degrees. */
  rotation: Degrees | null;
  /** How large the gradient is, where 1 fills the picture. */
  scale: Percent<0> | null;
  /** The width and height of the new picture, in pixels, or a picture to take them from. */
  size: Dimensions | Picture | null;
};

type Result = {
  /** The picture of the gradient. */
  image: Picture | null;
};

export default class Gradient {
  static meta = {
    name: "Gradient",
    description: "Make a picture that goes from one color to the next",
    tags: ["ramp", "linear gradient", "radial gradient", "round gradient", "conic", "angle", "sweep", "four color gradient", "4-color gradient", "blend", "fade", "background", "sky", "spot", "vignette", "color stops"],
    accent: "#ff9ecb",
    icon: `<svg viewBox="0 0 18 18" fill="none">
      <path d="M2 3.500h2.800v11H2z" fill="#5b6cff"/><path d="M4.8 3.500h2.800v11H4.800z" fill="#9468f0"/><path d="M7.6 3.500h2.800v11H7.600z" fill="#cf6bd6"/><path d="M10.4 3.500h2.800v11h-2.800z" fill="#ff86a8"/><path d="M13.2 3.500H16v11h-2.800z" fill="#ffc27a"/>
    </svg>`,
  };
  static [internal] = { defaultValue: (key: string) => /^color\d+$/.test(key) ? fresh(Number(key.slice(5))) : undefined };
  shape: Shape = "Linear";
  handles: Record<string, number> = Object.freeze({});
  color: Color[] = [fresh(0), fresh(1)];
  position: readonly [Pixels, Pixels] = [0, 0];
  rotation: Degrees = 0;
  scale: Percent<0> = 1;
  size: Dimensions = [1920, 1080];

  execute(given: readonly Row[]): Result[] {
    const { shape, handles } = this, names = rowKeys("color");
    foreseePass(() => [code(shape)]);
    return given.map(({ stops, color, size: wide, position, rotation: angle, scale: factor }) => {
      const shade = ramp(color, names, handles, shape === "Corners" ? undefined : stops, { title: "Color" }), size = pixels(wide);
      if (!shade || !size) return { image: null };
      const { colors } = shade, drawn = (inputs: Uniforms) => pass(code(shape), { ...inputs, size }) ?? { image: null };
      if (shape === "Corners") return drawn(inked(corners.map((_, i) => colors[i % colors.length]), [0, 0, 0, 0]));
      const rotation = shape === "Radial" ? 0 : angle, scale = shape === "Angular" ? 1 : factor;
      if (!position || rotation === null || scale === null) return { image: null };
      const way = wayOf(rotation);
      return drawn({ ...inked(colors, shade.stops), position, way, long: max(1e-6, spanOf(size, shape, way) * scale) });
    });
  }

  display(given: Row) {
    const { outputs, index } = all<Gradient>(), image = outputs[index]?.image;
    const { shape, handles } = this, { color, size: wide, position } = given;
    const size = pixels(wide), shade = ramp(color, rowKeys("color"), handles, shape === "Corners" ? undefined : given.stops);
    const radial = shape === "Radial", angular = shape === "Angular", plain = shape === "Corners";
    const rotation = radial ? 0 : given.rotation, scale = angular ? 1 : given.scale;
    const panel = canvas(face.width, face.height, p => {
      p.rect(0, 0, face.width, face.height, "glass");
      const frame = p.show(image, 16, 16, face.width - 32, face.height - 32);
      if (plain || !image || !shade || !size || !position || rotation == null || scale == null) return;
      const { used, colors } = shade, stops = given.stops ? [0, 1] : shade.stops, last = stops.length - 1, { scale: unit } = frame;
      const way = wayOf(rotation), span = spanOf(size, shape, way), long = span * scale * unit, middle = frame.at(position);
      const spotAt = (t: number) => {
        const axis: Vector2 = angular ? wayOf(rotation + t * 360) : radial ? [1, 0] : way;
        const length = angular ? arm : (radial ? t : t - 0.5) * long;
        return [middle[0] + length * axis[0], middle[1] - length * axis[1]] as const;
      }, spots = stops.map(spotAt);
      const places = spots.map(at => gp.within(at, face, 12)), fixed = plugged("position"), turned = plugged("rotation"), scaled = plugged("scale");
      const locked = !!(radial ? scaled : angular ? turned : scaled && turned);
      const path = angular ? gp.oval(middle, arm) + gp.trail([middle, spots[0]]) : gp.trail([spots[0], spots[last]]) + (radial && long < 1e5 ? gp.oval(middle, long) : "");
      const shift = ({ dx, dy }: Pull) => [moved(position[0], dx, 1 / unit, { stops: [0] }), moved(position[1], -dy, 1 / unit, { stops: [0] })];
      p.rect(0, 0, face.width, face.height, { cursor: "grab", onDrag: pull => ({ position: shift(pull) }) });
      p.rect(4, 4, face.width - 8, face.height - 8, {}, () => {
        guide(p, path, locked);
        if (!radial && places.every(at => Math.hypot(...minus(at, middle)) >= 18)) grip(p, middle, "position", pull => ({ position: shift(pull) }), true);
      });
      const order = stops.map((_, i) => i).slice(1, last).concat(angular ? [0] : [0, last]);
      for (const i of order) {
        const place = places[i];
        const onDrag = (pull: Pull) => {
          const { dx, dy } = pull;
          if (!dx && !dy) return;
          const [x, y] = minus(place, middle), spin = angular ? turn(atan2(x + dx, y + dy) - atan2(x, y)) : 0;
          const [forward, aside] = angular ? [spin * arm, 0] : radial ? [dx, dy] : [dx * way[0] - dy * way[1], dx * way[1] + dy * way[0]];
          const held = grabbed(places, stops, i, forward, aside);
          if (held && held < last) {
            const reach = angular ? 2 * PI * arm : long;
            if (!reach) return {};
            const at = moved(stops[held], forward, 1 / reach, { min: stops[held - 1], max: stops[held + 1] });
            return { handles: { ...handles, [used[held]]: at } };
          }
          if (angular) return { rotation: moved(rotation, spin * degrees, 1, { stops: 45 }) };
          if (radial) return held ? { scale: moved(scale, dx, 1 / unit / span, { min: 0, stops: [1] }) } : { position: shift(pull) };
          const side = held ? 1 : -1, half = side * span * scale / 2, still = fixed ? position : minus(position, times(way, half));
          const to = times(plus(times(way, half * (fixed ? 1 : 2)), [dx / unit, -dy / unit]), side);
          const lean = turned ? rotation : moved(rotation, turn(atan2(to[1], to[0]) - rotation / degrees) * degrees, 1, { stops: 45 });
          const next = wayOf(lean), width = spanOf(size, shape, next), whole = max(0, to[0] * next[0] + to[1] * next[1]) * (fixed ? 2 : 1);
          const large = scaled ? scale : moved(0, whole * unit, 1 / unit / width, { stops: [1] });
          const center = still.map((v, i) => moved(0, (v + side * large * width * next[i] / 2) * unit, 1 / unit, { stops: [0] }));
          return { position: center, rotation: lean, scale: large };
        };
        const inner = i > 0 && i < last;
        const keys = inner ? [] : angular ? ["rotation"] : radial ? [i ? "scale" : "position"] : locked ? ["rotation", "scale"] : ["position", "rotation", "scale"];
        if (inner || stops.slice(1, last).some(at => at === stops[i] || angular && at === 1)) keys.push("handles");
        p.circle(...place, inner ? 7.5 : 9, gripLook(12, { onDrag: controlDrag(keys, onDrag), id: used[i] }));
        if (!given.stops) p.circle(...place, inner ? 4.5 : 5.5, { fill: opaque(colors[i]), stroke: "bright", width: 0.8, opacity: loose(...keys) });
      }
      if (given.stops) shade.stops.forEach((t, i) => p.circle(...gp.within(spotAt(t), face, 12), 5, { fill: opaque(colors[i]), stroke: "cable", width: 2 }));
    });
    const colors = field("color");
    if (plain) {
      panel.hide("stops").hide("position");
      color.forEach((_, i) => colors.ports({ input: "color" + i, label: corners[i] ?? "Not used" }));
    }
    if (plain || radial) panel.hide("rotation");
    if (plain || angular) panel.hide("scale");
    return plate(panel.ports({ input: plain ? undefined : "stops", output: "image" }), colors, field("shape", { label: "" }),
      !plain && field("position", { step: 1 }), !plain && !radial && field("rotation", { step: 1 }), !plain && !angular && field("scale"),
      isPicture(wide) ? readout(extent(wide), { color: "cable" }).ports({ input: "size" }) : field("size"));
  }
}
