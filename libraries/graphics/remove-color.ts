import { color, glance, gp, input, instruments, node, number, output, texture, ui, type Color, type Numbers, type Picture, type Vector3 } from "@gemma/core";
import { clamp, filled, keysOf, light } from "@gemma/core/internal.ts";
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
const { abs, ceil, hypot, max, min, round, sqrt } = Math;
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

const face = { width: 266, height: 154 }, rail = 86, row = instruments.jack, bars = 48;
const chart = { width: 180, height: 3 * row }, room = { x: 12, y: 11, w: chart.width - 24, h: chart.height - 22 };

function sorted(image: Picture, key: Color) {
  const seen = glance(image);
  if (!seen) return null;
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

const signs = { tolerance: ["M9 31H15L20 20H25", 15, 31], softness: ["M9 31H11L22 20H25", 22, 20] } as const;
type Rail = keyof typeof signs;

export default node({
  name: "Remove Color",
  description: "Make one color of a picture transparent, like a green screen. Click the color in the picture",
  tags: ["chroma key", "transparent", "keying", "keyer", "keylight", "green screen", "blue screen", "luma key", "color key", "color to alpha", "color range", "magic wand", "spill", "despill", "cutout", "cut out", "matte", "mask"],
  accent: "#62e08a",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="m10.2 4.4 3.4 3.4-7 7-3.9.5.5-3.9Z" fill="currentColor" fill-opacity=".35"/><path d="m8.8 5.8 3.4 3.4M10.9 5.1l2-2a1.6 1.6 0 0 1 2.3 2.3l-2 2" /><path d="M10.5 15.5h5" stroke-dasharray="1.2 2.4"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to take the color out of."),
    color: input(color(), [0, 0.7, 0.25], "The color that becomes clear."),
    tolerance: input(number({ min: 0, max: 1, unit: "%" }), 0.25, "How different a color may be and still vanish, from 0 to 1."),
    softness: input(number({ min: 0, unit: "%" }), 0.45, "How gradual the change is from vanished to kept, from 0 to 1."),
  },
  outputs: {
    image: output(texture(), "The picture without that color."),
    mask: output(texture(), "White where the picture stays, black where it vanished."),
  },
  execute(given) {
    foresee(() => [code]);
    if (!filled(given)) return null;
    const { image, color: value, tolerance, softness } = given, { width, height } = image, { key, order, full, lean, tinted } = traits(value);
    return compute({ width, height, code, images: [image], targets: { image: "rgba16f", mask: "r32f" },
      buffers: [Float32Array.of(...key, tolerance, ...order, max(hard, softness), lean, full, tinted, 0)] });
  },
  actions: {
    pick({ start: { image }, x, y }) {
      const seen = image && glance(image);
      if (!seen) return {};
      const { width, height } = seen, data = pixelsAs(seen, "rgba8"), [across, up] = gp.fit(seen, face, 5).from([x, y]);
      const [left, top] = [width / 2 + across, height / 2 - up].map(Math.floor);
      const sum = [0, 0, 0, 0];
      for (let y = max(0, top - 1); y <= min(height - 1, top + 1); y++) for (let x = max(0, left - 1); x <= min(width - 1, left + 1); x++) {
        const at = 4 * (y * width + x), alpha = data[at + 3];
        for (let i = 0; i < 3; i++) sum[i] += data[at + i] * alpha;
        sum[3] += alpha;
      }
      const mean = (i: number) => round(1000 * sum[i] / sum[3] / 255) / 1000;
      return sum[3] ? { color: [mean(0), mean(1), mean(2)] } : {};
    },
    slide({ start: { tolerance, softness }, connected, from, dx, moved }) {
      if (!dx || tolerance === null || softness === null) return {};
      const ends = { tolerance: [tolerance, 1], softness: [tolerance + softness, 0] };
      const away = (key: Rail) => hypot(room.x + clamp(ends[key][0]) * room.w - from.x, (room.y + ends[key][1] * room.h - from.y) / 2);
      const key = keysOf(ends).filter(key => !connected.includes(key)).sort((a, b) => away(a) - away(b))[0];
      if (!key) return {};
      const zero = key === "softness" ? tolerance : 0;
      return { [key]: moved(clamp(ends[key][0]) - zero, dx, 1 / room.w, { min: 0, max: max(0, 1 - zero) }) };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value, result = outputs.image;
    const { color: value, tolerance, softness } = instruments.samples(context, ["color", "tolerance", "softness"]);
    const known = tolerance !== null && softness !== null, heaps = image && value && instruments.faultOf(image) === null ? sorted(image, value) : null;
    const { amber, mint } = instruments, driven = (key: keyof typeof ports) => ports[key].connected, fixed = driven("tolerance") && driven("softness");
    const x = (part: number) => room.x + room.w * clamp(part), foot = room.y + room.h;
    const scope = instruments.face(chart.width, chart.height, p => {
      const { draw } = p;
      p.well(0, 0, chart.width, chart.height);
      heaps?.forEach(({ level, color }, i) => {
        if (level) draw.rect(x(i / bars), foot - level * room.h, room.w / bars + 0.3, level * room.h, { fill: color });
      });
      if (!known) return;
      const start = tolerance, end = start + max(hard, softness), cut = min(1, end), top = foot - room.h * (cut - start) / (end - start);
      const line = `M${x(0)} ${foot}H${x(start)}L${x(cut)} ${top}${end < 1 ? `H${x(1)}` : ""}`;
      draw.path(`M${x(0)} ${room.y}V${foot}H${x(start)}L${x(cut)} ${top}V${room.y}Z`, { fill: "#0b1013a0" });
      p.guide(line, fixed ? mint : amber);
      for (const [key, at] of [["tolerance", [x(start), foot]], ["softness", [x(cut), top]]] as const) p.bead(...at, 5.6, driven(key), amber);
    });
    if (known) scope.cursor("ew-resize").onDrag(!fixed && ui.action("slide"));
    const field = (key: Rail) => ui.number(key, { max: 1, width: rail, height: row, inset: 32, sign({ draw, path }, { color }) {
      const [line, x, y] = signs[key];
      path(line, color, 1.4);
      draw.circle(x, y, 2.6, { fill: color });
    } });
    const picker = gp.div().absolute().inset(0).cursor("crosshair").onDrag(!driven("color") && ui.action("pick"), { follows: true });
    return [
      ui.ports(instruments.picturePanel(result, { ...face, grips: result ? [picker] : [] }), { input: "image", output: "image" }),
      ui.row([
        ui.column([ui.ports(instruments.colorField(context, "color", { width: rail, height: row, alpha: false }), { input: "color" }), field("tolerance"), field("softness")], { gap: "joined" }),
        ui.ports(ui.fixed(chart.width, chart.height, scope), { output: "mask" }),
      ], { gap: "joined" }),
    ];
  },
});
