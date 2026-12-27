import { array, input, node, number, output, texture, optional } from "@gemma/core";
import { canvas, field, plate, readout } from "@gemma/ui";
import { extent } from "@gemma/graphics/size.ts";
import { plural } from "@gemma/core/internal.ts";
import { resample, resampling } from "@gemma/graphics/resample.ts";
import { foreseePass } from "@gemma/graphics/shading.ts";
import { countsOf, thingRows } from "./panels.ts";
import { foreseePaint, paint } from "./painting.ts";
import { mostDetail } from "./shadows.ts";
import { calledIn, isAmbient, lightFrom, light, lights, sceneShape, shaderShape, standard, thingsOf, thingsShape, type Light } from "./shapes.ts";
import { clearSky } from "./sky.ts";
import { cameraShape, mapSize, stand, viewOf } from "./view.ts";

const pane = 284, glass = 222;
const sun = lights.from({ toward: lightFrom(-20, 50), intensity: 0.85, size: 3, shadows: true });

const sky = (intensity: number) => lights.from({ intensity, image: clearSky() });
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
    light: () => input(optional(array(light())), null, "A light that shines on them."),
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
    const { camera = stand, detail, surfaceShader = standard } = given, object = Object.values(given.object), light = Object.values(given.light).filter(lamps => lamps !== undefined);
    const shining = light.flat().filter(lamp => lamp !== null), told = { objects: countsOf(object), shadows: mostDetail(shining) };
    if (!camera || detail === null || !object.some(Boolean) || light.length && !light.some(Boolean) || !surfaceShader) return { image: null, depthMap: null, objectMap: null, scene: null, ...told };
    const view = viewOf(camera), size = mapSize(view), rough = mapSize(view, detail);
    const lamps = light.length ? lit(shining) : [sun, sky(0.35)];
    const objects = thingsOf(object), { image, maps } = paint(view, rough, objects, lamps, surfaceShader, calledIn(object, 1)), made = maps(size);
    return { image: rough.height < size.height ? resample(image, [size.width, size.height]) : image, ...made, scene: { camera, objects, ...made }, ...told };
  },
  display({ object, light }, { objects, shadows = 1, image }) {
    const screen = canvas(pane, glass, p => {
      p.rect(0, 0, pane, glass, "glass");
      p.show(image, 6, 6, pane - 12, glass - 32);
      if (image) p.show(extent(image), 8, glass - 24, pane - 16, 21, { size: 13, color: "quiet", align: "end" });
    });
    const limit = shadows < 1 ? " · ≤ " + 100 * shadows + "% shadow detail" : "";
    return plate(
      screen.ports({ input: "camera", output: "image", at: 0.13 }).ports({ input: "surfaceShader", output: "depthMap", at: 0.37 })
        .ports({ input: "object", output: "objectMap", at: 0.61 }).ports({ input: "light", output: "scene", at: 0.85 }),
      ...thingRows(object, objects),
      ...Object.entries(light).map(([input, value]) => readout(value && plural(value.filter(Boolean).length, "light") + limit, { color: "cable" }).ports({ input })),
      field("detail"),
    );
  },
});
