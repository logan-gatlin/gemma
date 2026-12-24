import { array, choice, gp, instruments, mediaError, number, readBuffer, role, texture, transforms, ui, union, vector } from "@gemma/core";
import { poses } from "./frame.js";
import { caption } from "./panels.js";
import { draw, isClosed, lightFrom, mostTriangles } from "./raster.js";
import { frameShape, geometry as Mesh, objectShape, placement as Place, lightShape, sampling, shaderShape } from "./material.js";
import { shadowMaps } from "./shadows.js";
import { show } from "./screen.js";
import { colorWidth } from "./surface.js";
import { complain } from "./preview.js";
import { cameraShape, mapSize } from "./view.js";

const width = 364, column = 82, pane = width - column, glass = 222, rim = 5, foot = 14, line = 30, gap = 7;
const jacks = { camera: "Camera", mesh: "Mesh", transform: "Transform", color: "Color", lights: "Lights", shader: "Shader" };
const samples = (config, shader) => config.aa || shader?.aa || "9×";
const sizes = { Full: 1, Half: 1 / 2, Quarter: 1 / 4 };
const mostPixels = 7680 * 4320;
const clay = [0.84, 0.84, 0.82], white = [1, 1, 1];

const missing = {
  camera: "No camera", mesh: "No mesh", transform: "No transform", color: "No color",
  around: "No light", above: "No light", fill: "No fill", lights: "No light", shader: "No shader",
};
const lack = (inputs, connected) => missing[Object.keys(missing).find(key =>
  inputs[key] === null && (key === "camera" || key === "mesh" || connected.includes(key)))];

const listOf = value => Array.isArray(value) ? value : [value];
const colorsOf = value => typeof value[0] === "number" ? [value] : value;

function painted({ position, normal, uv, face }, color, width) {
  const count = position.length / 9, inks = new Int32Array(count), tints = [];
  const mean = at => (color[at] + color[at + width] + color[at + 2 * width]) / 3;
  let kept = 0, red, green, blue;
  for (let i = 0; i < count; i++) {
    const at = 3 * width * i;
    if (width === 4 && Math.max(color[at + 3], color[at + 7], color[at + 11]) <= 0) continue;
    const r = mean(at), g = mean(at + 1), b = mean(at + 2);
    if (r !== red || g !== green || b !== blue) tints.push(red = r, green = g, blue = b);
    inks[kept] = tints.length / 3 - 1;
    if (kept < i) {
      position.copyWithin(9 * kept, 9 * i, 9 * i + 9);
      normal.copyWithin(9 * kept, 9 * i, 9 * i + 9);
      uv?.copyWithin(6 * kept, 6 * i, 6 * i + 6);
      face?.copyWithin(3 * kept, 3 * i, 3 * i + 3);
    }
    kept++;
  }
  return { position: position.subarray(0, 9 * kept), normal: normal.subarray(0, 9 * kept), uv, face, tints, inks };
}

const surfaces = new WeakMap();
function surfaceOf(mesh) {
  if (!surfaces.has(mesh)) {
    const plain = { position: readBuffer(mesh, "position"), normal: readBuffer(mesh, "normal") };
    if (mesh.mesh.uv?.length === 2) plain.uv = readBuffer(mesh, "uv");
    if (mesh.mesh.face === "number") plain.face = readBuffer(mesh, "face");
    const width = colorWidth(mesh), surface = width ? painted(plain, readBuffer(mesh, "color"), width) : plain;
    surfaces.set(mesh, { ...surface, closed: isClosed(surface.position) });
  }
  return surfaces.get(mesh);
}

function objectsOf(inputs, connected) {
  const lists = [
    listOf(inputs.mesh),
    connected.includes("transform") ? listOf(inputs.transform) : [null],
    connected.includes("color") ? colorsOf(inputs.color) : [null],
  ];
  const count = lists.some(list => !list.length) ? 0 : Math.max(...lists.map(list => list.length));
  return Array.from({ length: count }, (_, i) => {
    const [item, parent, color] = lists.map(list => list[i % list.length]), surface = surfaceOf(item.geometry ?? item);
    const { placement, material } = item;
    const transform = parent && placement ? transforms.join(transforms.solid(parent), transforms.solid(placement)) : parent ?? placement;
    const tint = material?.tint ?? white, base = color ?? (material || surface.tints ? white : clay);
    return { ...surface, transform, material, closed: surface.closed && material?.alpha !== "Blend", color: base.map((n, k) => n * tint[k]) };
  });
}

const oldControls = ["around", "above", "fill"];
function lighting(inputs, config, connected) {
  if (connected.includes("lights")) return listOf(inputs.lights);
  const read = key => connected.includes(key) ? inputs[key] : config[key];
  const fill = Math.max(0, Math.min(1, read("fill")));
  return [
    { mode: "Directional", toward: lightFrom(read("around"), read("above")), color: white, intensity: 1 - fill },
    { mode: "Ambient", toward: [0, 0, 0], color: white, intensity: fill },
  ];
}

const ranges = new WeakMap();
function rangeOf(depth, far) {
  if (!ranges.has(depth)) {
    const depths = readBuffer(depth), none = Math.fround(far);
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
  const [near, far] = rangeOf(depth, camera.far), short = n => instruments.formatNumber("default", n, { digits: 4 }).text;
  if (near > far) return word("Nothing in view", low);
  word(short(near) === short(far) ? short(near) : `${short(near)} to ${short(far)}`, mint);
}

const panel = (height, ...parts) => ui.fixed(width, height, gp.div().sizeFull().relative().children(parts));
const printed = (height, ...parts) => ui.fixed(column - gap, height, gp.div().sizeFull().relative().children(parts));
const beside = (height, paint) => instruments.face(pane, height, paint).absolute().left(column).top(0).size(pane, height);

export default {
  name: "Render",
  description: "Draw meshes through a camera, with light and shade, as a picture and a depth map",
  tags: ["3d", "draw", "picture", "image", "mesh", "surface", "shade", "shading", "light", "lighting", "lamp", "depth",
    "depth map", "occlusion", "antialiasing", "anti-aliasing", "aa", "camera", "scene", "view", "raster"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.6" y="2.8" width="14.8" height="12.4" rx="1"/><circle cx="9" cy="9" r="3.5"/><path d="M9 5.5a3.5 3.5 0 0 1 0 7z" fill="currentColor"/>
  </svg>`,
  inputs({ requested = [] }) {
    return {
      camera: cameraShape,
      mesh: union(Mesh, array(Mesh), objectShape, array(objectShape)),
      transform: role("optional", union(Place, array(Place))),
      color: role("optional", union(vector(3), array(vector(3)))),
      lights: role("override", union(lightShape, array(lightShape))),
      shader: role("override", shaderShape),
      ...Object.fromEntries(requested.filter(name => oldControls.includes(name)).map(name => [name, role("override", number())])),
    };
  },
  config: { size: "Full", aa: "", around: -20, above: 50, fill: 0.3 },
  actions: {
    samples({ x }) {
      return { aa: sampling[Math.max(0, Math.min(sampling.length - 1, Math.floor(x * sampling.length)))] };
    },
  },
  validate: { aa: value => value === "" || sampling.includes(value), size: choice(...Object.keys(sizes)) },
  outputs: { image: texture(), depth: texture({ format: "r32f" }), frame: frameShape },
  pixels: ["image", "depth"],
  execute({ inputs, config, connected }) {
    if (lack(inputs, connected)) return null;
    const { camera } = inputs, size = mapSize(camera, sizes[config.size]);
    if (size.width * size.height > mostPixels) throw "The picture is too large.";
    const objects = objectsOf(inputs, connected);
    if (objects.reduce((sum, { position }) => sum + position.length / 9, 0) > mostTriangles) throw "There are too many triangles.";
    const { lamps, maps } = shadowMaps(objects, lighting(inputs, config, connected), draw);
    const { image, depth, color, ids } = draw(camera, size, objects, lamps, { maps, source: inputs.shader?.source, aa: samples(config, inputs.shader) });
    if (color) poses.set(color, { camera, objects });
    return { image, depth, frame: color ? { color, depth, ids } : null };
  },
  display(context) {
    const { config, ports } = context, connected = Object.keys(ports).filter(key => ports[key].connected);
    const inputs = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key) ?? null]));
    const image = context.output("image"), depth = context.output("depth");
    const fault = image && mediaError(image), measured = depth && !mediaError(depth) ? depth : null;
    const screen = beside(glass, p => {
      p.well(0, 0, pane, glass);
      if (!image) return p.text(pane / 2, glass / 2 + 5, lack(inputs, connected) ?? "—", instruments.low, 14, "middle", pane - 24);
      if (fault) complain(p, fault, pane, glass - foot);
      else show(p, image, rim, rim, pane - 2 * rim, glass - 2 * rim - foot);
      const size = mapSize(inputs.camera, sizes[config.size]);
      p.text(pane / 2, glass - 7, size.width + " × " + size.height, instruments.low, 11);
    });
    const names = Object.entries(jacks), pitch = 36, level = i => glass / 2 + (i - (names.length - 1) / 2) * pitch;
    return [
      names.reduce((part, [input], i) => ui.ports(part, { input, at: level(i) / glass }),
        ui.ports(panel(glass, ...names.map(([, name], i) => caption(name, level(i))), screen), { output: "image" })),
      ui.ports(panel(line, caption("Depth", line / 2), beside(line, p => gauge(p, measured, inputs.camera))), { output: "depth" }),
      ui.ports(panel(line, caption("Frame", line / 2), beside(line, p => {
        p.well(0, 0, pane, line);
        p.text(pane - 12, 20, context.output("frame") ? "Linear HDR   ·   Depth   ·   IDs" : "—", instruments.low, 13, "end");
      })), { output: "frame" }),
      ...oldControls.filter(key => ports[key]).map(key => ui.ports(ui.labelValue(key, String(inputs[key] ?? "—")), { input: key })),
      ui.row([
        printed(34, caption("Size", 17)),
        instruments.bank("size", Object.keys(sizes), { width: pane }),
      ]),
      ui.row([
        printed(34, caption("Edges", 17)),
        instruments.bank(ui.action("samples"), sampling, {
          labels: ["Off", "5 samples", "9 samples"], width: pane, value: samples(config, inputs.shader),
        }),
      ]),
    ];
  },
};
