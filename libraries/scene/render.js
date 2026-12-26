import { array, choice, glance, gp, input, instruments, literal, mediaError, output, plural, texture, ui, union, variadic } from "@gemma/core";
import { resample } from "@gemma/graphics/resample.js";
import { thingRows } from "./panels.js";
import { paint } from "./painting.js";
import { calledIn, isAmbient, lightFrom, lightShape, sceneShape, shaderShape, standard, thingsOf, thingsShape } from "./shapes.js";
import { clearSky } from "./sky.js";
import { cameraShape, mapSize, plain } from "./view.js";

const pane = 284, glass = 222, line = 30;
const jacks = ["camera", "surfaceShader"];
const resolutions = { Full: 1, Half: 1 / 2, Quarter: 1 / 4 };
const mostPixels = 7680 * 4320;
const white = [1, 1, 1];
const sun = { toward: lightFrom(-20, 50), color: white, intensity: 0.85, size: 3, shadows: true };

const sky = intensity => ({ color: white, intensity, image: clearSky() });
const lit = lights => lights.some(isAmbient) ? lights : [...lights, sky(0.2)];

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

const emptiness = colors => colors.some((n, i) => i % 4 === 3 && n > 0) ? "Only see-through things in view" : "Nothing in view";

function gauge(p, depth, camera, image) {
  p.well(0, 0, pane, line);
  const { mint, low, dim } = instruments, y = line / 2, word = (text, color) => p.text(text, pane - 12, y + 5, color, 14, "end", pane - 24);
  if (!depth || !image || !camera) return word("—", dim);
  const range = rangeOf(depth, camera.far), empty = range?.[0] > range?.[1], colors = empty && glance(image)?.data;
  if (colors) return word(emptiness(colors), low);
  if (!range || empty) return;
  const from = 100, to = 206, look = { y, width: 56, size: 14, digits: 4 };
  const walls = (...parts) => parts.map(t => `M${from + (to - from) * t} ${y - 3.5 - 6.5 * t}v${7 + 13 * t}`).join("");
  p.path(`M11 ${y - 4.5}h9.5v9h-9.5zM20.5 ${y - 1.5}l5.5-3v9l-5.5-3`, low, 1.4);
  p.draw.path(gp.trail([[from, y - 3.5], [to, y - 10], [to, y + 10], [from, y + 3.5]], true), { fill: mint + "30" });
  p.path(walls(0.25, 0.5, 0.75), mint + "70", 1);
  p.path(walls(0, 1), mint, 1.8);
  p.number(range[0], { ...look, x: from - 8 - look.width });
  p.number(range[1], { ...look, x: to + 8, align: "start" });
}

const panel = (height, paint) => ui.fixed(pane, height, instruments.face(pane, height, paint));

export default {
  name: "Render",
  description: "Draw meshes, dots and lines through a camera, with light and shade, as a picture with a depth map and an object map",
  tags: ["3d", "draw", "picture", "image", "mesh", "surface", "shade", "shading", "light", "lighting", "lamp", "depth",
    "depth map", "occlusion", "antialiasing", "anti-aliasing", "aa", "camera", "scene", "view", "raster"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.6" y="2.8" width="14.8" height="12.4" rx="1"/><circle cx="9" cy="9" r="3.5"/><path d="M9 5.5a3.5 3.5 0 0 1 0 7z" fill="currentColor"/>
  </svg>`,
  inputs: {
    camera: input(cameraShape, null, "The camera to look through.", { role: "override" }),
    object: variadic(thingsShape, null, "A mesh, dots, lines or a list of objects to draw."),
    light: variadic(array(union(lightShape, literal(null))), null, "A light that shines on them.", { role: "optional" }),
    surfaceShader: input(shaderShape, null, "Your own code for how every surface looks.", { role: "override" }),
  },
  config: { resolution: "Full" },
  validate: { resolution: choice(...Object.keys(resolutions)) },
  outputs: {
    image: output(texture(), "The finished picture."),
    depthMap: output(texture(), "How far each pixel is from the camera."),
    objectMap: output(texture(), "Which object each pixel shows."),
    scene: output(sceneShape, "The camera, the objects and both maps together, for Motion Map."),
  },
  execute({ inputs, names, config, connected, exporting }) {
    const { object } = inputs, light = inputs.light.filter((_, i) => connected.includes(names.light[i])), camera = connected.includes("camera") ? inputs.camera : plain;
    if (!camera || !object.some(Boolean) || light.length && !light.some(Boolean) || connected.includes("surfaceShader") && !inputs.surfaceShader) return null;
    const size = mapSize(camera), rough = exporting ? size : mapSize(camera, resolutions[config.resolution]);
    if (size.width * size.height > mostPixels) throw "The picture is too large";
    const lamps = light.length ? lit(light.flat().filter(Boolean)) : [sun, sky(0.35)];
    const objects = thingsOf(object), { image, maps } = paint(camera, rough, objects, lamps, inputs.surfaceShader ?? standard, calledIn(object, 1)), made = maps(size);
    return { image: rough.height < size.height ? resample(image, [size.width, size.height]) : image, ...made, scene: { camera, objects, ...made } };
  },
  display(context) {
    const { ports } = context, camera = ports.camera.connected ? ports.camera.value : plain;
    const [image, depth] = ["image", "depthMap"].map(name => context.outputs[name]).map(made => made && !mediaError(made) ? made : null);
    const screen = instruments.picturePanel(context.outputs.image, { width: pane, height: glass, sized: true });
    const level = i => glass / 2 + (i - (jacks.length - 1) / 2) * instruments.jack;
    return [
      instruments.mount(screen, Object.fromEntries(jacks.map((input, i) => [input, level(i)])), { image: level(0), scene: level(1) }),
      ui.ports(panel(line, p => gauge(p, depth, camera, image)), { output: "depthMap" }),
      ui.ports(thingRows(ports.object), { output: "objectMap" }),
      ui.column([
        ...ports.light.map(({ name, value }) => ui.ports(ui.readout(value && plural(value.filter(Boolean).length, "light")), { input: name })),
        instruments.addInput("light"),
      ]),
      ui.select("resolution", { options: Object.keys(resolutions), label: "Resolution" }),
    ];
  },
};
