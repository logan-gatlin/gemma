import { array, input, instruments, node, number, output, texture, ui, type Vector3, optional } from "@gemma/core";
import { plural } from "@gemma/core/internal.ts";
import { resample, resampling } from "@gemma/graphics/resample.ts";
import { foreseePass } from "@gemma/graphics/shading.ts";
import { countsOf, thingRows } from "./panels.ts";
import { foreseePaint, paint } from "./painting.ts";
import { mostDetail } from "./shadows.ts";
import { calledIn, isAmbient, lightFrom, lightShape, sceneShape, shaderShape, standard, thingsOf, thingsShape, type Light } from "./shapes.ts";
import { clearSky } from "./sky.ts";
import { cameraShape, mapSize, plain } from "./view.ts";

const pane = 284, glass = 222;
const white: Vector3 = [1, 1, 1];
const sun: Light = { toward: lightFrom(-20, 50), color: white, intensity: 0.85, size: 3, shadows: true };

const sky = (intensity: number): Light => ({ color: white, intensity, image: clearSky() });
const lit = (lights: readonly Light[]) => lights.some(isAmbient) ? lights : [...lights, sky(0.2)];

export default node({
  name: "Render",
  description: "Draw meshes, dots and lines through a camera, with light and shade, as a picture with a depth map and an object map",
  tags: ["3d", "draw", "picture", "image", "mesh", "surface", "shade", "shading", "light", "lighting", "lamp", "depth",
    "depth map", "occlusion", "antialiasing", "anti-aliasing", "aa", "camera", "scene", "view", "raster", "resolution"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.6" y="2.8" width="14.8" height="12.4" rx="1"/><circle cx="9" cy="9" r="3.5"/><path d="M9 5.5a3.5 3.5 0 0 1 0 7z" fill="currentColor"/>
  </svg>`,
  inputs: {
    camera: input(optional(cameraShape), null, "The camera to look through."),
    object: () => input(optional(thingsShape), null, "A mesh, dots, lines or a list of objects to draw."),
    light: () => input(optional(array(lightShape)), null, "A light that shines on them."),
    surfaceShader: input(optional(shaderShape), null, "Your own code for how every surface looks."),
    detail: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 1, "How finely the picture is drawn; less is softer and faster."),
  },
  outputs: {
    image: output(texture(), "The finished picture."),
    depthMap: output(texture(), "How far each pixel is from the camera."),
    objectMap: output(texture(), "Which object each pixel shows."),
    scene: output(sceneShape, "The camera, the objects and both maps together, for Motion Map."),
  },
  execute(given) {
    foreseePaint();
    foreseePass(() => [resampling("cubic")]);
    const { camera = plain, detail, surfaceShader = standard } = given, object = Object.values(given.object), light = Object.values(given.light).filter(lamps => lamps !== undefined);
    const shining = light.flat().filter(lamp => lamp !== null), told = { objects: countsOf(object), shadows: mostDetail(shining) };
    if (!camera || detail === null || !object.some(Boolean) || light.length && !light.some(Boolean) || !surfaceShader) return { image: null, depthMap: null, objectMap: null, scene: null, ...told };
    const size = mapSize(camera), rough = mapSize(camera, detail);
    const lamps = light.length ? lit(shining) : [sun, sky(0.35)];
    const objects = thingsOf(object), { image, maps } = paint(camera, rough, objects, lamps, surfaceShader, calledIn(object, 1)), made = maps(size);
    return { image: rough.height < size.height ? resample(image, [size.width, size.height]) : image, ...made, scene: { camera, objects, ...made }, ...told };
  },
  display(context, { objects, shadows = 1 }: { readonly objects?: readonly (string | null)[]; readonly shadows?: number }) {
    const { ports } = context, screen = instruments.picturePanel(context.outputs.image, { width: pane, height: glass, sized: true });
    const levels = (names: string[]) => Object.fromEntries(names.map((name, i) => [name, glass / 2 + (i - (names.length - 1) / 2) * instruments.jack]));
    const limit = shadows < 1 ? ` · room for ${100 * shadows} % shadow detail` : "";
    return [
      instruments.mount(screen, levels(["camera", "surfaceShader"]), levels(["image", "depthMap", "scene"])),
      ui.ports(thingRows(ports.object, objects), { output: "objectMap" }),
      ui.column([
        ...ports.light.map(({ name, value }) => ui.ports(ui.readout(value && plural(value.filter(Boolean).length, "light") + limit), { input: name })),
        instruments.addInput("light"),
      ]),
      ui.number("detail"),
    ];
  },
});
