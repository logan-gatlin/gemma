import { all, type Percent, type Points, type Span, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { isList, mustMatch, nodeError, plugged, plural, rangeOf, typeOf } from "@gemma/core/internal.ts";
import type { Location, Place } from "@gemma/motion/elements.ts";
import { field, plate, readout, words } from "@gemma/ui";
import { faced, isDeep, isSeveral, pointsOf, standOf, type Faced } from "./facing.ts";
import { modeKeys, scene } from "./facing-view.ts";
import { home } from "./orbit.ts";
import type { Frames, Places, Spots } from "./places.ts";

const middle: Frames = Object.freeze([{ x: [1, 0], y: [0, 1], origin: [0, 0] }] as const);
const single = (places: Seats): places is Transform | Vector2 | Vector3 => Array.isArray(places) ? typeof places[0] === "number" : !("length" in places);

function asked({ places, target, strength }: Row, aim: string) {
  if (places === null || target === null || strength === null) return null;
  const stand = standOf(places === undefined ? middle : single(places) ? [places] as Places | Frames : places), deep = isDeep(typeOf("target"), target);
  if (typeof strength !== "number") mustMatch(["Strength", "Places"], strength, stand);
  const each = aim === "One each" && isSeveral(target);
  if (each) mustMatch(["Target", "Places"], target, stand);
  return { stand, targets: pointsOf(target, each), each, deep, solid: deep || places !== undefined && isDeep(typeOf("places"), places), strength };
}

function only({ x, y, z, origin }: Faced, i = 0) {
  const wide = z ? 3 : 2, read = (axis: Float64Array) => Array.from(axis.subarray(wide * i, wide * i + wide));
  return Number.isNaN(origin[wide * i]) ? null : { x: read(x), y: read(y), ...z && { z: read(z) }, origin: read(origin) } as unknown as Transform;
}

type Seats = Spots | Frames | Transform | Vector2 | Vector3;
type Target = Vector2 | Vector3;
type Targets = Target | Points<Place> | readonly (Location | null)[];
type Turned<P, T> = P extends Vector3 | Transform<3> ? Transform<3>
  : T extends Vector3 ? Transform<3>
  : T extends Vector2 ? Transform<2> : Transform;
type Share = Percent & Span<0, 1>;

type Row<P = Seats, T = Targets> = {
  /** What to turn, with one in the middle if nothing is connected. */
  places?: P | null;
  /** The point to look at, or a list of points. */
  target: T | null;
  /** How far to turn, from 0 to 1, or a number for each place. */
  strength: Share | readonly (Share | null)[] | null;
};

type Result<P, T> = {
  /** Each place turned toward its target. */
  transforms: (P extends Vector2 | Vector3 | Transform ? Turned<P, T> : readonly (Transform | null)[]) | null;
};

export default class LookAt<P extends Seats, T extends Targets> {
  static meta = {
    name: "Look At",
    description: "Turn places or transforms toward a point, toward the nearest of several, or each toward its own",
    tags: ["aim", "point at", "face", "facing", "follow", "track", "direction", "angle", "rotate", "rotation", "turn", "target", "toward", "eyes", "arrow", "orient", "constraint", "compass", "2d", "3d"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M10.2 7.800 7.400 15.600 5.900 12.100 2.400 10.600Z" fill="currentColor"/><circle cx="13.800" cy="4.200" r="2.400"/>
    </svg>`,
  };
  view = home;
  target: Target = [180, 80, 60];
  strength: Share = 1;
  aim: "Nearest" | "One each" = "Nearest";
  private sides?: (Float64Array | undefined)[];

  execute(rows: readonly Row<P, T>[]): Result<P, T>[] {
    const { aim } = this;
    let sides: LookAt<P, T>["sides"];
    const results = rows.map((given, i) => {
      const plan = asked(given, aim);
      if (!plan) return { transforms: null };
      const { sides: next, ...made } = faced(plan.stand, { ...plan, sides: this.sides?.[i] });
      if (next) (sides ??= [])[i] = next;
      const many = given.places && !single(given.places);
      return { transforms: many ? Array.from({ length: made.length }, (_, i) => only(made, i)) : only(made) };
    });
    this.sides = sides;
    return results as Result<P, T>[];
  }

  display(given: Row) {
    const { index } = all<LookAt<P, T>>(), sides = this.sides?.[index];
    const { target, strength } = given, several = target ? isSeveral(target) : isList(typeOf("target")), free = plugged("target") ? null : target as Vector2 | Vector3 | null;
    const plan = nodeError() ? null : asked(given, this.aim);
    const spans = strength !== null && typeof strength !== "number" ? rangeOf(strength.map(n => n ?? 0)) : null;
    return plate(
      scene(this, plan && { ...plan, sides, target: free }).ports({ input: "places", output: "transforms" }),
      several ? readout(plan && plural(plan.targets.length / 3, "point"), { color: "cable" }).ports({ input: "target" }) : field("target", { step: 1 }),
      several && field("aim", { label: "" }),
      spans ? readout(spans[0] > spans[1] ? null : [...new Set(spans)].map(n => words(n, "%")).join(" – "), { color: "cable" }).ports({ input: "strength" }) : field("strength"),
      free && modeKeys(free),
    );
  }
}
