import { all, delta, gp, type Several, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, field, moved, plate } from "@gemma/ui";
import { clamp, equalValues, nodeError, plugged, previewAmong } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { mount, thingRows } from "./panels.ts";
import { paint } from "./painting.ts";
import { hitOf, mark, pick, type Hit, type Pick as Asked } from "./picking.ts";
import { sized } from "./portrait.ts";
import { calledIn, lightFrom, lights, standard, thingsOf, type Things, type Wired } from "./shapes.ts";
import { stand, viewOf, type Camera, type View } from "./view.ts";
import { picking } from "./wgsl.ts";

const pane = 284, glass = 176;
const lamps = [lights.from({ toward: lightFrom(-20, 50), intensity: 0.8 }), lights.from({ intensity: 0.2 })];
const lit: Vector3 = [0.02, 0.6, 0.35], missed: { readonly [K in keyof Hit]: K extends "over" ? boolean : Hit[K] | null } = { objectNumber: null, item: null, copy: null, position: null, over: false };

interface Seen {
  readonly camera: Camera; readonly things: Wired; readonly spot: Vector2; readonly size?: Vector2;
  readonly asked?: Asked | null; readonly hit: Hit | null;
}
type Framed = Pick<View, "frame">;
const roomOf = ({ frame }: Framed, size?: Vector2 | null) => size ?? frame;
function spotOf(camera: Framed, position: Vector2, size?: Vector2 | null): Vector2 {
  const [wide, high] = roomOf(camera, size), [width, height] = camera.frame;
  return [(0.5 + position[0] / wide) * width, (0.5 - position[1] / high) * height];
}
const mounted = (camera: Framed) => mount(camera, { x: 0, y: 0, width: pane, height: glass, margin: 6 });
const isWithin = ({ frame }: Framed, spot: Vector2) => spot.every((n, i) => n >= 0 && n <= frame[i]);

function shown(camera: View, object: Wired, hit: Hit | null) {
  const { w, h } = mounted(camera), { image } = paint(camera, sized({ width: w, height: h }), thingsOf(object), lamps, standard, calledIn(object, 0));
  return hit ? mark(image, camera, object, hit, lit) : image;
}

type Row = {
  /** The camera to look through. */
  camera?: Camera | null;
  /** A mesh, dots, lines or a list of objects to choose among. @label Object */
  object: Several<Things | null | undefined>;
  /** The point in the picture to look under, such as the mouse. */
  position: Vector2 | null;
  /** The size of the window that the position belongs to, such as the one that Pointer gives. @label Window size */
  size?: Vector2 | null;
};

type Result = {
  /** Which object input holds what lies under the point, counted from 0. @label Object # */
  objectNumber: number | null;
  /** Which item in the list of that input lies under the point, counted from 0. @label Item # */
  item: number | null;
  /** Which copy of that item lies under the point, counted from 0. @label Copy # */
  copy: number | null;
  /** The place in space that was hit. */
  position: Vector3 | null;
  /** Whether the previous request hit an object, while the crosshairs show the current point. */
  over: boolean | null;
};

export default class PickObject {
  static meta = {
    name: "Pick Object",
    description: "Find which object, and which of its copies, lies under a point of the picture a camera sees",
    tags: ["raycast", "ray cast", "ray", "hover", "render pick", "picking", "mouse", "pointer", "cursor", "interactive", "click", "touch", "select",
      "hit test", "under the mouse", "3d", "scene", "camera"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9.5 14.6 7.2 15.9 1.8 12.8V6.6l5.4-3.1 5.4 3.1M1.8 6.6l5.4 3.1M7.2 9.7v6.2"/><path d="M9.6 7.4 16.4 10.8 13.3 11.8 12.2 14.9Z" fill="currentColor"/>
    </svg>`,
  };
  position: Vector2 = [0, 0];

  private requests: (Seen | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    foresee(() => [picking]);
    this.requests.length = given.length;
    return given.map(({ camera = stand, object: things, position, size }, i) => {
      if (!camera || !position || !things.some(Boolean) || size === null) {
        this.requests[i] = null;
        return { ...missed, over: null };
      }
      const before = this.requests[i], view = viewOf(camera), spot = spotOf(view, position, size);
      const anew = !before || !equalValues(camera, before.camera) || !equalValues(size, before.size)
        || things.length !== before.things.length || things.some((item, k) => item !== before.things[k]) || spot.some((n, k) => n !== before.spot[k]);
      const hit = before?.asked ? hitOf(before.asked) : before?.asked === null ? null : before?.hit ?? null;
      if (anew) {
        delta();
        const asked = isWithin(view, spot) ? pick(view, things, spot, calledIn(things, 0)) : null;
        this.requests[i] = { camera, size, things, spot, asked, hit };
      } else if ("asked" in before) {
        this.requests[i] = { camera, size, things, spot, hit };
      }
      return this.requests[i]?.hit ?? missed;
    });
  }

  display({ camera: given = stand, object: things, size, position }: Row) {
    const camera = given && viewOf(given), wired = plugged("position");
    const seen = this.requests[all<PickObject>().index], over = !!seen?.hit;
    const picture = camera && !nodeError() && things.some(Boolean) ? shown(camera, things, seen?.hit ?? null) : null;
    const screen = canvas(pane, glass, p => {
      p.rect(0, 0, pane, glass, "glass");
      if (!camera || !picture) return void p.show(null, 0, 0, pane, glass);
      const { left, top, w, h, at } = mounted(camera), [wide, high] = roomOf(camera, size);
      p.show(seen?.asked ? previewAmong(picture, 3) : picture, left, top, w, h);
      const place = (way: number, long: number, room: number) => moved(0, clamp(way, -long / 2, long / 2), room / long, { stops: [0] });
      p.rect(0, 0, pane, glass, { cursor: "crosshair", onDrag: ({ from, dx, dy }) => ({
        position: [place(from.x + dx - left - w / 2, w, wide), place(top + h / 2 - from.y - dy, h, high)],
      }) });
      if (!position) return;
      const [x, y] = at(spotOf(camera, position, size)), gap = 7;
      if (!(x >= left && x <= left + w && y >= top && y <= top + h)) return;
      const cross = `M${left} ${y}H${Math.max(left, x - gap)}M${Math.min(left + w, x + gap)} ${y}H${left + w}M${x} ${top}V${Math.max(top, y - gap)}M${x} ${Math.min(top + h, y + gap)}V${top + h}`;
      for (const [d, stroke, width] of [[cross, wired ? "cable" : "hand", 1.2], [gp.oval([x, y], gap), over || wired ? "cable" : "hand", 1.8]] as const) {
        p.path(d, { stroke: "#0b1013c0", width: width + 2 });
        p.path(d, { stroke, width });
      }
      if (seen?.asked) {
        p.circle(x, y, gap - 1, "#0b1013d0");
        for (const dx of [-3.5, 0, 3.5]) p.circle(x + dx, y, 1.2, "hand");
      } else if (over) p.circle(x, y, 2.4, { fill: "cable", stroke: "#0b1013b0" });
    });
    return plate(
      screen.ports({ input: "camera", at: 0.2 }).ports({ input: "size" }).ports({ input: "object", at: 0.8 }),
      field("position"),
      ...thingRows(things, true),
      field(">position").ports({ output: "position" }),
      field(">objectNumber"), field(">item"), field(">copy"), field(">over"),
    );
  }
}
