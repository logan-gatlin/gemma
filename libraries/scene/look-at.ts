import { array, choice, input, node, number, optional, output, points, setting, transform, typeOf, union, vector, type Kind, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { isList, mustMatch, plural, rangeOf } from "@gemma/core/internal.ts";
import { place } from "@gemma/motion/elements.ts";
import { field, plate, readout, words } from "@gemma/ui";
import { depthsOf, faced, isDeep, isSeveral, pointsOf, standOf, type Faced, type Shares, type Targets } from "./facing.ts";
import { modeKeys, scene } from "./facing-view.ts";
import { viewSetting } from "./orbit.ts";
import { framesShape, spot, spots, type Frames, type Places } from "./places.ts";
import { spread } from "./placing.ts";
import { placement } from "./shapes.ts";

type Seats = Places | Frames | Transform | Vector2 | Vector3;
interface Given { readonly places: Seats | null | undefined; readonly target: Targets | null; readonly strength: Shares | null; readonly aim: string }
const share = number({ min: 0, max: 1, span: [0, 1], unit: "%" }), point = union(vector(2), vector(3));
const many = (kind?: Kind) => isList(kind) || kind?.type === "any";
const middle: Frames = Object.freeze([{ x: [1, 0], y: [0, 1], origin: [0, 0] }] as const);
const single = (places: Seats): places is Transform | Vector2 | Vector3 => Array.isArray(places) ? typeof places[0] === "number" : !("length" in places);

function asked({ places, target, strength, aim }: Given) {
  if (places === null || target === null || strength === null) return null;
  const stand = standOf(places === undefined ? middle : single(places) ? [places] as Places | Frames : places), deep = isDeep(typeOf("target"), target);
  if (typeof strength !== "number") mustMatch(["Strength", "Places"], strength, stand);
  const each = aim === "One each" && isSeveral(target);
  if (each) mustMatch(["Target", "Places"], target, stand);
  return { stand, targets: pointsOf(target, each), each, deep, solid: deep || places !== undefined && isDeep(typeOf("places"), places), strength };
}

function wides(target: unknown) {
  const wired = typeOf<Kind>("target"), places = typeOf<Kind>("places"), aims = wired ? depthsOf(wired) : [isDeep(wired, target) ? 3 : 2] as const, seats = places ? depthsOf(places) : [2] as const;
  return [...new Set(aims.flatMap(a => seats.map(b => a > b ? a : b)))];
}

function only({ x, y, z, origin }: Faced, i = 0) {
  const wide = z ? 3 : 2, read = (axis: Float64Array) => Array.from(axis.subarray(wide * i, wide * i + wide));
  return Number.isNaN(origin[wide * i]) ? null : { x: read(x), y: read(y), ...z && { z: read(z) }, origin: read(origin) } as unknown as Transform;
}

export default node({
  name: "Look At",
  description: "Turn places or transforms toward a point, toward the nearest of several, or each toward its own",
  tags: ["aim", "point at", "face", "facing", "follow", "track", "direction", "angle", "rotate", "rotation", "turn", "target", "toward", "eyes", "arrow", "orient", "constraint", "compass", "2d", "3d"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M10.2 7.800 7.400 15.600 5.900 12.100 2.400 10.600Z" fill="currentColor"/><circle cx="13.800" cy="4.200" r="2.400"/>
  </svg>`,
  settings: { aim: setting(choice("Nearest", "One each"), "Nearest"), view: viewSetting },
  inputs: {
    places: input(optional(union(spots, framesShape, vector(3), vector(2), placement, array(spot), array(placement))), null, "What to turn, with one in the middle if nothing is connected."),
    target: input(union(vector(3), vector(2), points({ position: point }, "place"), array(place)), [180, 80, 60], "The point to look at, or a list of points."),
    strength: input(union(share, array(share)), 1, "How far to turn, from 0 to 1, or a number for each place."),
  },
  outputs({ target }) {
    const shape = spread(wides(target), n => transform(n));
    const kind: Kind = many(typeOf("places")) ? array(shape) : shape;
    return { transforms: output(kind as Kind<readonly (Transform | null)[]>, "Each place turned toward its target.") };
  },
  execute(given, { sides: before }) {
    const plan = asked(given as Given);
    if (!plan) return null;
    const { sides = null, ...made } = faced(plan.stand, { ...plan, sides: before });
    const all = !many(typeOf("places")) ? only(made) : wides(given.target).length === 1 ? made : Array.from(made.x.subarray(0, made.length), (_, i) => only(made, i));
    return { transforms: all as readonly (Transform | null)[] | null, sides };
  },
  display(given, { sides, error }) {
    const { target, strength, view } = given, several = isList(typeOf("target")), free = typeOf("target") ? null : target as Vector2 | Vector3 | null, plan = error ? null : asked(given as Given);
    const spans = strength !== null && typeof strength !== "number" ? rangeOf(strength.map(n => n ?? 0)) : null;
    return plate(
      scene(plan && { ...plan, sides, view, target: free }).ports({ input: "places", output: "transforms" }),
      several ? readout(plan && plural(plan.targets.length / 3, "point"), { color: "cable" }).ports({ input: "target" }) : field("target", { step: 1 }),
      several && field("aim", { label: "" }),
      spans ? readout(spans[0] > spans[1] ? null : [...new Set(spans)].map(n => words(n, "%")).join(" – "), { color: "cable" }).ports({ input: "strength" }) : field("strength"),
      free && modeKeys(free),
    );
  },
});
