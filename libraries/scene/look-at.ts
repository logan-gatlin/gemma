import type { Percent, Span, Transform, Vector2, Vector3 } from "@gemma/core";
import { isList, nodeError, plugged, plural, typeOf } from "@gemma/core/internal.ts";
import { field, plate, readout } from "@gemma/ui";
import { face, several, type Point, type Seat, type Targets } from "./facing.ts";
import { modeKeys, scene } from "./facing-view.ts";
import { home } from "./orbit.ts";

type Share = Percent & Span<0, 1>;
type Row<P = Seat, T = Targets> = {
  /** What to turn, with one in the middle if nothing is connected. */
  place?: P;
  /** The point to look at, or a list of points. */
  target: T;
  /** How far to turn, from 0 to 1. */
  strength: Share;
};

type Result<P, T> = {
  /** The place turned toward its target. */
  transform: P extends Vector3 | Transform<3> ? Transform<3>
    : P extends Vector2 | Transform<2> ? T extends Vector2 ? Transform<2> : T extends Vector3 ? Transform<3> : Transform : Transform;
};

export default class LookAt<P extends Seat = Transform<2>, T extends Targets = Point> {
  static meta = {
    name: "Look At",
    description: "Turn a place or transform toward a point or the nearest of several",
    tags: ["aim", "point at", "face", "facing", "follow", "track", "direction", "angle", "rotate", "rotation", "turn", "target", "toward", "eyes", "arrow", "orient", "constraint", "compass", "2d", "3d"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M10.2 7.800 7.400 15.600 5.900 12.100 2.400 10.600Z" fill="currentColor"/><circle cx="13.800" cy="4.200" r="2.400"/>
    </svg>`,
  };
  view = home;
  target: Point = [180, 80, 60];
  strength: Share = 1;
  private side?: Vector3;

  execute({ place, target, strength }: Row<P, T>): Result<P, T> | undefined {
    if (!place && plugged("place")) return;
    const { transform, side } = face(place, target, strength, this.side);
    this.side = side;
    return { transform } as Result<P, T>;
  }

  display({ place, target, strength }: Partial<Row>) {
    const many = target ? several(target) : isList(typeOf("target")), free = plugged("target") || !target || several(target) || "position" in target ? null : target;
    const shown = nodeError() || !target || strength === undefined || !place && plugged("place") ? null : face(place, target, strength, this.side);
    return plate(
      scene(this, shown, free).ports({ input: "place", output: "transform" }),
      many ? readout(shown && plural(shown.goals.length, "point"), { color: "cable" }).ports({ input: "target" }) : field("target", { step: 1 }),
      field("strength"), free && modeKeys(free),
    );
  }
}
