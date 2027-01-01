import { transforms, type Vector2, type Vector3 } from "@gemma/core";
import { internal, plugged, vectors } from "@gemma/core/internal.ts";
import { Button } from "@gemma/motion/transport.ts";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { axisGlow } from "./orbit.ts";
import { resetRow } from "./panels.ts";
import { trackball, turnBy } from "./trackball.ts";
import { stand, viewOf, type Camera, type View } from "./view.ts";

type Row = { position: Vector2; pressed: boolean; camera?: Camera; initial: Vector3; reset?: boolean };
type Result = { rotation: Vector3 };

const width = 222, height = 170, radius = 68, pace = 180 / (0.6 * Math.PI);
const { dot, plus, times } = vectors;

function ball(p: Pen, rotation: Vector3, { right, up, forward }: View, pressed: boolean) {
  const { x, y, z } = transforms.from({ rotation }), axes = [x, y, z];
  const at = (v: Vector3): Vector2 => [width / 2 + radius * dot(right, v), height / 2 - radius * dot(up, v)];
  p.circle(width / 2, height / 2, radius + 5, "hole");
  p.circle(width / 2, height / 2, radius, { fill: ["#577577", "#13262c", 38], stroke: pressed ? "hand" : "steel", width: 2 });
  axes.forEach((_, i) => {
    const a = axes[(i + 1) % 3], b = axes[(i + 2) % 3];
    const front = Math.atan2(-dot(forward, b), -dot(forward, a));
    const arc = Array.from({ length: 41 }, (_, j) => {
      const angle = front + Math.PI * (j / 40 - 0.5);
      return at(plus(times(a, Math.cos(angle)), b, Math.sin(angle)));
    });
    p.path(arc, { stroke: axisGlow[i], width: 2.2 });
  });
  axes.forEach((axis, i) => {
    if (dot(forward, axis) < 0) p.circle(...at(axis), 5, { fill: axisGlow[i], stroke: "#12232a", width: 1.5 });
  });
}

export default class TurnByHand {
  static meta = {
    name: "Turn by Hand",
    description: "Drag with Pointer or turn the ball to set the rotation of Transform 3D",
    tags: ["3d", "spin", "trackball", "drag", "rotate", "rotation", "mouse", "touch", "finger", "cube"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9" cy="9" r="7"/><path d="M7 2.5c-3 4-2 10 4 13M2 8c3 3 10 4 14 0M12 6l4 2-1 4"/>
    </svg>`,
  };
  static [internal] = {
    portWords() {
      return {
        inputs: {
          position: "The mouse or finger position in pixels, from Pointer.",
          pressed: "Turn while this is on and keep the last rotation when it goes off.",
          camera: "The same camera as Render, so the turn follows the drag on screen.",
          initial: "The rotation in degrees to start from and return to on Reset.",
          reset: "Return to Initial and stay there while this is on.",
        },
        outputs: { rotation: "The current rotation in degrees, for Transform 3D." },
      };
    },
  };
  position: Vector2 = [0, 0];
  pressed = false;
  initial: Vector3 = [0, 0, 0];
  reset = false;
  private button = new Button();
  private start?: Vector3;
  private previous?: Vector2;
  private rotation = this.initial;

  execute({ position, pressed, camera = stand, initial, reset }: Row): Result {
    const home = this.button.read() || this.button.down || reset, start = this.start;
    if (home || !start || initial.some((n, i) => n !== start[i])) this.rotation = initial;
    else if (pressed && this.previous) {
      const [x, y] = this.previous;
      this.rotation = turnBy(this.rotation, position[0] - x, y - position[1], pace, viewOf(camera));
    }
    this.start = initial;
    this.previous = pressed && !home ? position : undefined;
    return { rotation: this.rotation };
  }

  display({ camera = stand, pressed, reset }: Partial<Row>, result?: Result) {
    return plate(
      canvas(width, height, p => {
        p.rect(0, 0, width, height, "glass");
        if (!result) return p.show(null, 0, 0, width, height);
        const view = viewOf(camera);
        ball(p, result.rotation, view, !!pressed);
        if (!plugged("initial")) p.circle(width / 2, height / 2, radius, { cursor: "grab", onDrag: { initial: trackball(result.rotation, radius, view) } });
      }).ports({ input: "position", at: 0.2 }).ports({ input: "pressed", output: "rotation" }).ports({ input: "camera", at: 0.8 }),
      field("initial", { step: 1, unit: "°" }),
      resetRow(width, this.button, reset),
    );
  }
}
