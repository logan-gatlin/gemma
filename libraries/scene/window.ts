import { all, transforms, type Transform, type Vector2, type Vector3, type Range, type Step, type Names } from "@gemma/core";
import { nodeError, spaces } from "@gemma/core/internal.ts";
import { pixels } from "@gemma/graphics/size.ts";
import { field, plate } from "@gemma/ui";
import { cameras, optics, type Camera } from "./view.ts";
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

type Row = {
  /** Where the screen hangs and how it is turned, instead of upright in the middle of the scene. */
  screen?: Transform<3> | null;
  /** Where the eye is, counted right, up and toward the visitor from the middle of the scene. */
  eye: Vector3 | null;
  /** The width and height of the screen, in the units of the scene. */
  size: readonly [Range<0> & Step<1>, Range<0> & Step<1>] & Names<["Width","Height"]> | null;
};

type Result = {
  /** The camera that looks through the window, for Render. */
  camera: Camera | null;
};

export default class Window {
  static meta = {
    name: "Window",
    description: "Turn a screen into a window: a camera that sees the scene behind it as an eye that walks past would",
    tags: ["3d", "camera", "perspective", "off-axis", "head tracking", "parallax", "visitor", "eye", "wall", "screen", "projection", "illusion", "anamorphic", "depth", "corner", "cave"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 2.5h14v7H2zM9 2.5v7M5 15.2q4-4 8 0"/><circle cx="9" cy="14.8" r="1.2" fill="currentColor"/>
    </svg>`,
  };
  eye: Vector3 = start;
  size: readonly [Range<0> & Step<1>, Range<0> & Step<1>] & Names<["Width","Height"]> = [1600, 900];

  private eyes: Vector3[] = [];

  execute(given: readonly Row[]): Result[] {
    this.eyes.length = given.length;
    return given.map(({ screen = upright, eye, size }, i) => {
      const at = this.eyes[i] = eye ?? this.eyes[i] ?? start;
      if (!screen || !size) return { camera: null };
      if (!size.every(n => n > 0)) throw "The screen size must be above 0";
      const frame = frameOf(screen);
      return { camera: cameraAt(spaces.point(transforms.inverse(frame)!, at), size, frame) };
    });
  }

  display({ screen, eye, size }: Row) {
    const at = eye ?? this.eyes[all<Window>().index] ?? start;
    return plate(
      room(at, size, frameOf(screen ?? upright), !!nodeError()).ports({ input: "screen", at: 0.3 }).ports({ input: "eye", output: "camera", at: 0.7 }),
      field("eye", { label: "", step: 1 }),
      field("size"),
    );
  }
}
