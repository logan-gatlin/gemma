import { input, node, optional, output, transform, transforms, vector, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { spaces } from "@gemma/core/internal.ts";
import { pixels } from "@gemma/graphics/size.ts";
import { field, plate } from "@gemma/ui";
import { cameras, cameraShape, optics } from "./view.ts";
import { room } from "./window-view.ts";

const start: Vector3 = [0, 0, 1000], upright = spaces.identity(3) as Transform<3>;
const frameOf = (screen: Transform<3>): Transform<3> => ({ ...spaces.rotation(screen) as Transform<3>, origin: screen.origin });

function cameraAt([x, y, z]: Vector3, [width, height]: Vector2, frame: Transform<3>) {
  const share = Math.max(1, optics.frame[0] / Math.max(width, height)), distance = Math.max(z, Math.max(width, height) / 1000);
  return cameras.from({
    position: spaces.point(frame, [x, y, distance]), target: spaces.point(frame, [x, y, 0]), up: frame.y, angle: Math.atan(height / 2 / distance) * 360 / Math.PI,
    frame: pixels([width * share, height * share]), clip: [distance / 100, Math.max(optics.clip[1], 100 * distance)], shift: [-x / width, -y / height],
  });
}

export default node({
  name: "Window",
  description: "Turn a screen into a window: a camera that sees the scene behind it as an eye that walks past would",
  tags: ["3d", "camera", "perspective", "off-axis", "head tracking", "parallax", "visitor", "eye", "wall", "screen", "projection", "illusion", "anamorphic", "depth", "corner", "cave"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 2.5h14v7H2zM9 2.5v7M5 15.2q4-4 8 0"/><circle cx="9" cy="14.8" r="1.2" fill="currentColor"/>
  </svg>`,
  inputs: {
    screen: input(optional(transform(3)), null, "Where the screen hangs and how it is turned, instead of upright in the middle of the scene."),
    eye: input(vector(3), start, "Where the eye is, counted right, up and toward the visitor from the middle of the scene."),
    size: input(vector(2, { names: ["Width", "Height"], min: 0, step: 1 }), [1600, 900], "The width and height of the screen, in the units of the scene."),
  },
  outputs: {
    camera: output(cameraShape, "The camera that looks through the window, for Render."),
  },
  execute({ screen = upright, eye, size }, { last = start }: { readonly last?: Vector3 }) {
    const at = eye ?? last;
    if (!screen || !size) return { camera: null, last: at };
    if (!size.every(n => n > 0)) throw "The screen size must be above 0";
    const frame = frameOf(screen);
    return { camera: cameraAt(spaces.point(transforms.inverse(frame)!, at), size, frame), last: at };
  },
  display: ({ screen, eye, size }, { last, error }) => plate(
    room(eye ?? last ?? start, size, frameOf(screen ?? upright), !!error).ports({ input: "screen", at: 0.3 }).ports({ input: "eye", output: "camera", at: 0.7 }),
    field("eye", { label: "", step: 1 }),
    field("size"),
  ),
});
