import { array, choice, glance, instruments, mediaError, plural, role, texture, ui, union } from "@gemma/core";
import { paint } from "./painting.js";
import { lightFrom, lightShape, shaderShape, standard, thingsShape } from "./shapes.js";
import { cameraShape, createCamera, lenses, mapSize, optics, stand } from "./view.js";

const pane = 284, glass = 222, line = 30;
const jacks = ["camera", "mesh", "lights", "shader"];
const sizes = { Full: 1, Half: 1 / 2, Quarter: 1 / 4 };
const mostPixels = 7680 * 4320;
const white = [1, 1, 1];
const plain = createCamera({ ...stand, up: [0, 1, 0], lens: lenses[0], ...optics });
const sun = { mode: "Directional", toward: lightFrom(-20, 50), color: white, intensity: 0.85 };
const sky = { mode: "Ambient", toward: [0, 0, 0], color: white, intensity: 0.15 };

const listOf = value => Array.isArray(value) ? value : [value];
const lit = lights => lights.some(({ mode }) => mode === "Ambient") ? lights : [...lights, sky];

const ranges = new WeakMap();
function rangeOf(depth, far) {
  if (!ranges.has(depth)) {
    const depths = glance(depth, "r32f")?.data, none = Math.fround(far);
    if (!depths) return null;
    let near = Infinity, deep = -Infinity;
    for (let i = 0; i < depths.length; i++) {
      const n = depths[i];
      if (n >= none) continue;
      if (n < near) near = n;
      if (n > deep) deep = n;
    }
    ranges.set(depth, [near, deep]);
  }
  return ranges.get(depth);
}

function gauge(p, depth, camera) {
  p.well(0, 0, pane, line);
  const { mint, low, dim } = instruments, word = (text, color) => p.text(pane - 12, line / 2 + 5, text, color, 14, "end", pane - 24);
  if (!depth || !camera) return word("—", dim);
  const range = rangeOf(depth, camera.far);
  if (!range) return;
  const [near, far] = range, short = n => instruments.formatNumber("default", n, { digits: 4 }).text;
  if (near > far) return word("Nothing in view", low);
  word(short(near) === short(far) ? short(near) : `${short(near)} to ${short(far)}`, mint);
}

const panel = (height, paint) => ui.fixed(pane, height, instruments.face(pane, height, paint));

export default {
  name: "Render",
  description: "Draw meshes through a camera, with light and shade, as a picture with a depth map and an object map",
  tags: ["3d", "draw", "picture", "image", "mesh", "surface", "shade", "shading", "light", "lighting", "lamp", "depth",
    "depth map", "occlusion", "antialiasing", "anti-aliasing", "aa", "camera", "scene", "view", "raster"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.6" y="2.8" width="14.8" height="12.4" rx="1"/><circle cx="9" cy="9" r="3.5"/><path d="M9 5.5a3.5 3.5 0 0 1 0 7z" fill="currentColor"/>
  </svg>`,
  inputs: {
    camera: role("override", cameraShape),
    mesh: thingsShape,
    lights: role("override", union(lightShape, array(lightShape))),
    shader: role("override", shaderShape),
  },
  config: { size: "Full" },
  validate: { size: choice(...Object.keys(sizes)) },
  outputs: { image: texture(), depth: texture(), ids: texture() },
  labels: { inputs: { mesh: "Objects", shader: "Surface shader" }, outputs: { depth: "Depth map", ids: "Object map" } },
  pixels: ["image", "depth"],
  execute({ inputs, config, connected }) {
    const { mesh } = inputs, camera = connected.includes("camera") ? inputs.camera : plain;
    if (!mesh || connected.some(key => inputs[key] === null)) return null;
    const size = mapSize(camera, sizes[config.size]);
    if (size.width * size.height > mostPixels) throw "The picture is too large.";
    const lamps = lit(connected.includes("lights") ? listOf(inputs.lights) : [sun]);
    const { image, maps } = paint(camera, size, listOf(mesh), lamps, inputs.shader ?? standard);
    return { image, ...maps() };
  },
  display(context) {
    const { ports } = context, camera = ports.camera.connected ? ports.camera.value : plain;
    const depth = context.output("depth"), measured = depth && !mediaError(depth) ? depth : null;
    const screen = instruments.picturePanel(context.output("image"), { width: pane, height: glass, sized: true });
    const level = i => glass / 2 + (i - (jacks.length - 1) / 2) * instruments.jack;
    return [
      instruments.mount(screen, Object.fromEntries(jacks.map((input, i) => [input, level(i)])), { image: glass / 2 }),
      ui.ports(panel(line, p => gauge(p, measured, camera)), { output: "depth" }),
      ui.ports(panel(line, p => {
        p.well(0, 0, pane, line);
        const things = context.output("ids") && ports.mesh.value, count = things?.points ? things.length : listOf(things).filter(Boolean).length;
        p.text(pane - 12, line / 2 + 5, count ? plural(count, things.points ? "dot" : "object") : "—", count ? instruments.mint : instruments.dim, 14, "end");
      }), { output: "ids" }),
      instruments.bank("size", Object.keys(sizes), { label: "Size" }),
    ];
  },
};
