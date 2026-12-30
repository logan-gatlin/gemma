import { all, type Percent, type Picture, type Several, type Span } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { extent } from "@gemma/graphics/size.ts";
import { resample, resampling } from "@gemma/graphics/resample.ts";
import { foreseePass } from "@gemma/graphics/shading.ts";
import { lightRows, present, thingRows } from "./panels.ts";
import { foreseePaint, paint } from "./painting.ts";
import { mostDetail } from "./shadows.ts";
import { calledIn, daylight, isAmbient, sky, standard, thingsOf, type Light, type Scene, type Shader, type Things } from "./shapes.ts";
import { mapSize, stand, viewOf, type Camera } from "./view.ts";

const pane = 284, glass = 222;

const lit = (lights: readonly Light[]) => lights.some(isAmbient) ? lights : [...lights, sky(0.2)];

type Row = {
  /** The camera to look through. */
  camera?: Camera | null;
  /** A mesh, dots, lines, Gaussian splats or a list of objects to draw. */
  object: Several<Things | null | undefined>;
  /** A light that shines on them. */
  light: Several<readonly (Light | null)[] | null | undefined>;
  /** Your own code for how every surface looks. */
  surfaceShader?: Shader | null;
  /** How finely the picture is drawn; less is softer and faster. */
  detail: Percent & Span<0, 1> | null;
};

type Result = {
  /** The finished picture. */
  image: Picture | null;
  /** Distance from the camera to the first opaque surface. */
  depthMap: Picture | null;
  /** Which opaque object each pixel shows. */
  objectMap: Picture | null;
  /** The camera, the objects and both maps together, for Motion Map. */
  scene: Scene | null;
};

export default class Render {
  static meta = {
    name: "Render",
    description: "Draw meshes, dots, lines and Gaussian splats through a camera, with a depth map and an object map",
    tags: ["3d", "gaussian splat", "draw", "picture", "image", "mesh", "surface", "shade", "shading", "light", "lighting", "lamp", "depth",
      "depth map", "occlusion", "antialiasing", "anti-aliasing", "aa", "camera", "scene", "view", "raster", "resolution"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <rect x="1.6" y="2.8" width="14.8" height="12.4" rx="1"/><circle cx="9" cy="9" r="3.5"/><path d="M9 5.5a3.5 3.5 0 0 1 0 7z" fill="currentColor"/>
    </svg>`,
  };
  detail: Percent & Span<0, 1> = 1;

  execute(given: readonly Row[]): Result[] {
    foreseePaint();
    foreseePass(() => [resampling("cubic")]);
    return given.map(row => this.render(row));
  }

  private render({ camera = stand, detail, surfaceShader = standard, object, light: lights }: Row) {
    const light = lights.filter(lamps => lamps !== undefined);
    const shining = light.flat().filter(lamp => lamp !== null);
    if (!camera || detail === null || !object.some(present) || light.length && !shining.length || !surfaceShader) return { image: null, depthMap: null, objectMap: null, scene: null };
    const view = viewOf(camera), size = mapSize(view), rough = mapSize(view, detail);
    const lamps = light.length ? lit(shining) : daylight();
    const objects = thingsOf(object), { image, maps } = paint(view, rough, objects, lamps, surfaceShader, calledIn(object, 1)), made = maps(size);
    return { image: rough.height < size.height ? resample(image, [size.width, size.height]) : image, ...made, scene: { camera, objects, ...made } };
  }

  display({ object, light }: Row) {
    const { outputs, index } = all<Render>(), image = outputs[index]?.image;
    const shadows = mostDetail(light.flat().filter(lamp => !!lamp));
    const screen = canvas(pane, glass, p => {
      p.rect(0, 0, pane, glass, "glass");
      p.show(image, 6, 6, pane - 12, glass - 32);
      if (image) p.show(extent(image), 8, glass - 24, pane - 16, 21, { size: 13, color: "quiet", align: "end" });
    });
    const limit = shadows < 1 ? " · ≤ " + 100 * shadows + "% shadow detail" : "";
    return plate(
      screen.ports({ input: "camera", output: "image", at: 0.13 }).ports({ input: "surfaceShader", output: "depthMap", at: 0.37 })
        .ports({ input: "object", output: "objectMap", at: 0.61 }).ports({ input: "light", output: "scene", at: 0.85 }),
      ...thingRows(object),
      ...lightRows(light, limit),
      field("detail"),
    );
  }
}
