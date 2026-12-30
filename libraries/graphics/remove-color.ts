import { all, gp, rgba, type Color, type Numbers, type Handler, type Vector3, type Picture, type Percent } from "@gemma/core";
import { controlDrag, clamp, filled, light } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, row } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { sampled } from "./monitor.ts";
import { foresee } from "./foresee.ts";
import { compute, pixelsAs } from "./pass.ts";

const code = `struct Settings { key: vec3f, tolerance: f32, order: vec3f, softness: f32, lean: f32, full: f32, tinted: f32 }
@group(0) @binding(0) var<storage, read> settings: Settings;
@group(0) @binding(1) var cutout: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var mask: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var picture: texture_2d<f32>;

fn tint(c: vec3f, edge: f32) -> f32 {
  let order = vec3u(settings.order);
  let u = c[order.x] - c[order.z];
  let v = c[order.y] - c[order.z];
  let m = settings.lean;
  let a = u - (1.0 - m) * v;
  let b = (1.0 - m) * u + m * v;
  return max(0.0, mix(min(a, b), (a + b) / 2.0, edge)) / (1.0 - m + m * m);
}
fn screen(c: vec3f, edge: f32) -> f32 {
  return saturate(tint(c, edge) / max(settings.full, 1e-5));
}
fn difference(c: vec3f) -> f32 {
  let key = settings.key;
  let most = max(key[u32(settings.order.x)], 1e-5);
  let far = abs(saturate(c) - key) / max(key, 1.0 - key);
  let share = tint(c, 0.0) / max(settings.full, 1e-5);
  let rest = c - share * key;
  let white = max(rest.r, max(rest.g, rest.b));
  let pale = white / max(white + share * most, 1e-5);
  let missing = pow(saturate(1.0 - share), 1.0 + saturate(1.0 - 2.0 * pale));
  let other = max(max(missing, pow(pale * saturate(share), 2.0)), -min(rest.r, min(rest.g, rest.b)) / most);
  return saturate(mix(max(far.r, max(far.g, far.b)), other, settings.tinted));
}
fn near(at: vec2i) -> f32 {
  let c = textureLoad(picture, clamp(at, vec2i(0), vec2i(textureDimensions(picture)) - 1), 0);
  return screen(c.rgb / max(c.a, 1e-5), 0.0);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(mask))) { return; }
  let c = textureLoad(picture, id.xy, 0);
  let seen = c.rgb / max(c.a, 1e-5);
  let far = difference(seen);
  let kept = saturate((far - settings.tolerance) / settings.softness);
  let at = vec2i(id.xy);
  let edge = max(max(near(at + vec2i(3, 0)), near(at - vec2i(3, 0))), max(near(at + vec2i(0, 3)), near(at - vec2i(0, 3))));
  let behind = mix(min(1.0 - far, 1.0 - kept), screen(seen, edge), settings.tinted);
  var own = max(vec3f(0), seen - behind * settings.key) / max(1.0 - behind, 0.1);
  let order = vec3u(settings.order);
  let shine = settings.tinted * tint(own, edge);
  own[order.x] -= shine;
  own[order.y] -= shine * settings.lean;
  let clean = mix(seen, own, saturate(5.0 * settings.softness));
  textureStore(cutout, id.xy, vec4f(clean, 1) * kept * c.a);
  textureStore(mask, id.xy, vec4f(kept * c.a));
}`;
const { abs, ceil, max, min, round, sqrt } = Math;
const hard = 0.001, lights = Float64Array.from({ length: 256 }, (_, n) => light.linear(n / 255));

function traits(value: Color) {
  const lit = (i: 0 | 1 | 2) => light.linear(clamp(value[i])), key: Vector3 = [lit(0), lit(1), lit(2)], order = [0, 1, 2].sort((a, b) => key[b] - key[a]), [most, middle, least] = order.map(i => key[i]);
  const full = most - least, t = clamp((full / (most + 0.02) - 0.15) / 0.25);
  return { key, order, full, lean: full && (middle - least) / full, tinted: t * t * (3 - 2 * t) };
}

function differenceFrom({ key, order: [i, j, k], full, lean, tinted }: ReturnType<typeof traits>) {
  return (c: Numbers) => {
    const u = c[i] - c[k], v = c[j] - c[k];
    const share = max(0, min(u - (1 - lean) * v, (1 - lean) * u + lean * v)) / (1 - lean + lean * lean) / max(full, 1e-5), most = max(key[i], 1e-5);
    const rest = key.map((n, k) => c[k] - share * n), white = max(...rest), pale = white / max(white + share * most, 1e-5), far = max(...key.map((n, k) => abs(c[k] - n) / max(n, 1 - n)));
    const other = max(clamp(1 - share) ** (1 + clamp(1 - 2 * pale)), (pale * clamp(share)) ** 2, -min(...rest) / most);
    return clamp(far + (other - far) * tinted);
  };
}

const width = 294, height = 170, rail = 106, bars = 48;
const chart = { width: width - rail - 7, height: 130 }, room = { x: 13, y: 13, w: chart.width - 26, h: chart.height - 26 };

function sorted(seen: NonNullable<ReturnType<typeof sampled>>, key: Color) {
  const { width, height } = seen, data = pixelsAs(seen, "rgba8"), step = ceil(sqrt(width * height / 6000)), far = differenceFrom(traits(key));
  const heaps = Array.from({ length: bars }, () => [0, 0, 0, 0]);
  for (let y = 0; y < height; y += step) for (let x = 0; x < width; x += step) {
    const at = 4 * (y * width + x), alpha = data[at + 3];
    if (!alpha) continue;
    const heap = heaps[min(bars - 1, far([lights[data[at]], lights[data[at + 1]], lights[data[at + 2]]]) * bars | 0)];
    for (let i = 0; i < 3; i++) heap[i] += data[at + i] / 255 * alpha;
    heap[3] += alpha;
  }
  const most = max(...heaps.map(heap => heap[3]));
  return most ? heaps.map(([r, g, b, a]) => ({ level: sqrt(a / most), color: a ? gp.hex([r / a, g / a, b / a]) : "" })) : null;
}

type Row = {
  /** The picture to take the color out of. */
  image: Picture | null;
  /** The color that becomes clear. */
  color: Color | null;
  /** How different a color may be and still vanish, from 0 to 1. */
  tolerance: Percent | null;
  /** How gradual the change is from vanished to kept, from 0 to 1. */
  softness: Percent<0> | null;
};

type Result = {
  /** The picture without that color. */
  image: Picture | null;
  /** White where the picture stays, black where it vanished. */
  mask: Picture | null;
};

export default class RemoveColor {
  static meta = {
    name: "Remove Color",
    description: "Make one color of a picture transparent, like a green screen. Click the color in the picture",
    tags: ["chroma key", "transparent", "keying", "keyer", "keylight", "green screen", "blue screen", "luma key", "color key", "color to alpha", "color range", "magic wand", "spill", "despill", "cutout", "cut out", "matte", "mask"],
    accent: "#62e08a",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="m10.2 4.4 3.4 3.4-7 7-3.9.5.5-3.9Z" fill="currentColor" fill-opacity=".35"/><path d="m8.8 5.8 3.4 3.4M10.9 5.1l2-2a1.6 1.6 0 0 1 2.3 2.3l-2 2" /><path d="M10.5 15.5h5" stroke-dasharray="1.2 2.4"/>
    </svg>`,
  };
  color: Color = rgba(0, 0.7, 0.25);
  tolerance: Percent = 0.25;
  softness: Percent<0> = 0.45;

  execute(given: readonly Row[]): Result[] {
    return given.map(row => {
      foresee(() => [code]);
      if (!filled(row)) return { image: null, mask: null };
      const { image, color: value, tolerance, softness } = row, { width, height } = image, { key, order, full, lean, tinted } = traits(value);
      return compute({ width, height, code, images: [image], targets: { image: "rgba16f", mask: "r32f" },
        buffers: [Float32Array.of(...key, tolerance, ...order, max(hard, softness), lean, full, tinted, 0)] });
    });
  }

  display({ image, color, tolerance, softness }: Row) {
    const { outputs, index } = all<RemoveColor>(), result = outputs[index];
    const seen = image && sampled(image), heaps = seen && color && sorted(seen, color);
    const picture = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const frame = p.show(result?.image ?? (seen ? null : image), 5, 5, width - 10, height - 10);
      if (!seen || !image) return;
      p.rect(...frame.box, { cursor: "crosshair", onDrag: ({ x, y }) => {
        const { width, height } = seen, data = pixelsAs(seen, "rgba8"), [across, up] = frame.from([x, y]);
        const left = Math.floor(width * (0.5 + across / image.width)), top = Math.floor(height * (0.5 - up / image.height));
        const sum = [0, 0, 0, 0];
        for (let y = max(0, top - 1); y <= min(height - 1, top + 1); y++) for (let x = max(0, left - 1); x <= min(width - 1, left + 1); x++) {
          const at = 4 * (y * width + x), alpha = data[at + 3];
          for (let i = 0; i < 3; i++) sum[i] += data[at + i] * alpha;
          sum[3] += alpha;
        }
        if (sum[3]) return { color: [...sum.slice(0, 3).map(n => round(1000 * n / sum[3] / 255) / 1000), color ? color[3] : 1] };
      } });
    }).ports({ input: "image", output: "image" });
    const scope = canvas(chart.width, chart.height, p => {
      const x = (part: number) => room.x + room.w * clamp(part), foot = room.y + room.h;
      p.rect(0, 0, chart.width, chart.height, "glass");
      heaps?.forEach(({ level, color }, i) => {
        if (level) p.rect(x(i / bars), foot - level * room.h, room.w / bars + 0.3, level * room.h, color);
      });
      if (tolerance === null || softness === null) return;
      const end = tolerance + max(hard, softness), cut = clamp(end), top = foot - room.h * clamp((cut - tolerance) / (end - tolerance));
      const line = `M${x(0)} ${foot}H${x(tolerance)}L${x(cut)} ${top}${end < 1 ? `H${x(1)}` : ""}`;
      p.path(line + `V${room.y}H${x(0)}Z`, { fill: "#0b1013a0" });
      p.path(line, { stroke: "hand", width: 1.6 });
      for (const [key, part, y, zero, initial] of [["tolerance", tolerance, foot, 0, tolerance], ["softness", cut, top, tolerance, softness]] as const) {
        const onDrag: Handler = ({ dx }) => ({ [key]: dx ? moved(clamp(part) - zero, dx, 1 / room.w, { min: 0, max: max(0, 1 - zero) }) : initial });
        p.circle(x(part), y, 8, gripLook(13, { color: "hand", onDrag: controlDrag(key, onDrag), cursor: "ew-resize" }));
      }
    }).ports({ output: "mask" });
    const controls = column(field("color").size(rail, 34),
      field("tolerance").size(rail, 34), field("softness", { max: 1 }).size(rail, 34));
    return plate(picture, row(controls, scope));
  }
}
