import { array, input, node, optional, output, transform, transforms, vector, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { spaces, vectors } from "@gemma/core/internal.ts";
import { pixels } from "@gemma/graphics/size.ts";
import { field, plate } from "@gemma/ui";
import { placedOf } from "./copies.ts";
import { countsOf, lightRows, thingRows } from "./panels.ts";
import { daylight, light, object, objects, thingsOf, thingsShape, type Item, type Light, type Thing } from "./shapes.ts";
import { cameras, cameraShape, optics } from "./view.ts";
import { footprints, room } from "./window-view.ts";

const start: Vector3 = [0, 0, 1000], upright = spaces.identity(3) as Transform<3>;
const frameOf = (screen: Transform<3>): Transform<3> => ({ ...spaces.rotation(screen) as Transform<3>, origin: screen.origin });

const leaning = ([x, y, z]: Vector3, frame: Transform<3>, back: Transform) => transforms.join(transforms.join(frame, { ...upright, z: [-x / z, -y / z, 1] }), back);

function seen(thing: Item | null, lean: Transform<3>): Thing | null {
  if (!thing) return null;
  const { geometry, placement, material } = placedOf(thing) as Thing;
  return objects.from({ geometry, placement: transforms.join(lean, placement), ...material && { material } });
}
const cast = (light: Light, lean: Transform<3>): Light => ({
  ...light, ...light.toward && { toward: vectors.unit(spaces.direction(lean, light.toward)) ?? light.toward }, ...light.position && { position: spaces.point(lean, light.position) },
});

function cameraAt(distance: number, [width, height]: Vector2, frame: Transform<3>) {
  const share = Math.max(1, optics.frame[0] / Math.max(width, height));
  return cameras.from({
    position: spaces.point(frame, [0, 0, distance]), target: frame.origin, up: frame.y, angle: Math.atan(height / 2 / distance) * 360 / Math.PI,
    frame: pixels([width * share, height * share]), clip: [distance / 100, Math.max(optics.clip[1], 100 * distance)],
  });
}

export default node({
  name: "Window",
  description: "Turn a screen into a window: the scene behind it moves as it would for an eye that walks past",
  tags: ["3d", "camera", "perspective", "off-axis", "head tracking", "parallax", "visitor", "eye", "wall", "screen", "projection", "illusion", "anamorphic", "depth", "corner", "cave"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2.5h14v7H2zM9 2.5v7M5 15.2q4-4 8 0"/><circle cx="9" cy="14.8" r="1.2" fill="currentColor"/>
  </svg>`,
  inputs: {
    object: () => input(optional(thingsShape), null, "A mesh, dots, lines or a list of objects behind the window, or in front of it."),
    light: () => input(optional(array(light())), null, "A light that shines on them."),
    screen: input(optional(transform(3)), null, "Where the screen hangs and how it is turned, instead of upright in the middle of the scene."),
    eye: input(vector(3), start, "Where the eye is, counted right, up and toward the visitor from the middle of the scene."),
    size: input(vector(2, { names: ["Width", "Height"], min: 0, step: 1 }), [1600, 900], "The width and height of the screen, in the units of the scene."),
  },
  outputs: {
    objects: output(array(object()), "The objects as the eye sees them, for Render."),
    lights: output(array(light()), "The lights that go with them, for Render; without a light, the sun and the sky."),
    camera: output(cameraShape, "The camera that goes with them, for Render."),
  },
  execute({ object, light, screen = upright, eye, size }, { last = start }: { readonly last?: Vector3 }) {
    const rows = Object.values(object), lamps = Object.values(light).filter(row => row !== undefined), at = eye ?? last;
    const told = { last: at, counts: countsOf(rows), footprints: () => screen && footprints(thingsOf(rows), frameOf(screen)) };
    if (!screen || !size) return { objects: null, lights: null, camera: null, ...told };
    if (!size.every(n => n > 0)) throw "The screen size must be above 0";
    const frame = frameOf(screen), back = transforms.inverse(frame)!, [x, y, z] = spaces.point(back, at), distance = Math.max(z, Math.max(...size) / 1000);
    const lean = leaning([x, y, distance], frame, back), shining = lamps.length ? lamps.flat().filter(lamp => lamp !== null) : daylight();
    return {
      objects: rows.some(Boolean) ? thingsOf(rows).map(thing => seen(thing, lean)) : null,
      lights: !lamps.length || lamps.some(Boolean) ? shining.map(lamp => cast(lamp, lean)) : null,
      camera: cameraAt(distance, size, frame), ...told,
    };
  },
  display: ({ object, light, screen, eye, size }, { last, counts, footprints, error }) => plate(
    room(eye ?? last ?? start, size, frameOf(screen ?? upright), footprints ?? [], !!error)
      .ports({ input: "object", output: "objects", at: 0.13 }).ports({ input: "light", output: "lights", at: 0.36 }).ports({ input: "screen", at: 0.585 }).ports({ input: "eye", output: "camera", at: 0.81 }),
    field("eye", { label: "", step: 1 }),
    field("size"),
    ...thingRows(object, counts),
    ...lightRows(light),
  ),
});
