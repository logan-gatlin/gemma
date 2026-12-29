import { boolean, gp, input, output, transform, transforms, union, vector, type Transform, type Vector2, typeOf, type Kind } from "@gemma/core";
import { node, spaces, vectors } from "@gemma/core/internal.ts";
import { depths, finite, spread } from "./placing.ts";
import { field, plate, travel } from "@gemma/ui";
import { scope, type Point } from "./scope.ts";

interface Holding { readonly child: Transform | null; readonly parent: Transform | null; readonly position: boolean | null; readonly rotation: boolean | null; readonly scale: boolean | null }
const movedTo = (transform: Transform, place: (i: number) => number) => ({ ...transform, origin: transform.origin.map((_, i) => place(i)) }) as unknown as Transform;
function hold({ child, parent, position, rotation, scale }: Holding) {
  if (!child || !parent || position === null || rotation === null || scale === null) return null;
  const turn = rotation !== scale ? spaces.rotation(parent) : null;
  const linear = scale && movedTo(parent, () => 0), back = linear && turn && transforms.inverse(turn);
  const carry = !linear ? turn : rotation ? linear : back && transforms.join(back, linear);
  const axes = carry ? transforms.join(carry, child) : child;
  const held = parent.origin.length > axes.origin.length ? spaces.solid(axes) : axes;
  const at = position ? spaces.point(parent, child.origin) : child.origin;
  return movedTo(held, i => at[i] ?? 0);
}

function linkage(parent: Transform | null, held: Transform | null | undefined, follows: boolean) {
  const solid = !!(parent?.z || held?.z);
  const tips = (t: Transform): Point[] => {
    const { origin, x, y, z } = solid ? spaces.solid(t) : t;
    return [x, y, ...z ? [z] : []].map(axis => vectors.plus(origin, axis, 100));
  };
  const points = [parent, held].flatMap(frame => frame ? [frame.origin, ...tips(frame)] : []);
  const reach = travel("reach", follows ? 1 : 0);
  return scope(solid, points, 0.1, (p, at) => {
    if (!parent) {
      p.path([[94, 88], [194, 88]], { stroke: "#48605e", width: 7 });
      for (const x of [94, 194]) {
        p.circle(x, 88, 13, { fill: "#192c2d", stroke: "#56716e", width: 2 });
        p.circle(x, 88, 4, { stroke: "#56716e", width: 1.6 });
      }
      return;
    }
    const a = at(parent.origin), b = held && at(held.origin);
    if (b && reach) p.path([a, vectors.mix(a, b, reach)], { stroke: "steel", width: 9 });
    function piece(frame: Transform, center: Vector2, color: string, fill: string) {
      const [u, v] = tips(frame).map(tip => vectors.minus(at(tip), center));
      const local = (s: number, t: number) => vectors.plus(vectors.plus(center, u, s), v, t);
      const profile = [[-0.45, -0.4], [0.45, -0.4], [0.45, 0.4], [0.15, 0.4], [0, 0.22], [-0.15, 0.4], [-0.45, 0.4]];
      const outline = gp.trail(profile.map(([s, t]) => local(s, t)), true);
      p.path(outline, { fill: color, opacity: 0.35 });
      p.path(outline, { stroke: color, width: 1.6 });
      p.path([center, local(0, 0.86)], { stroke: color, width: 2 });
      p.circle(...local(0, 0.86), 2.6, color);
      p.circle(...center, 5, { fill, lift: 1 });
      p.circle(...center, 1.6, "#101c20");
    }
    piece(parent, a, "hand", "brass");
    if (held && b) piece(held, b, "cable", "steel");
  }).ports({ input: "parent", at: 0.32 }).ports({ input: "child", at: 0.68 }).ports({ output: "transform" });
}

const either = union(transform(2), transform(3)), follows = boolean({ names: ["Stays", "Follows"] });

export default node({
  whole: "each",
  name: "Parent",
  description: "Hold one transform by another and choose what it follows",
  tags: ["attachment", "transform", "attach", "child", "follow", "inherit", "constraint", "group", "chain", "2d", "space", "3d", "move together"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="2" width="8" height="8" rx="1.5"/><rect x="11" y="11" width="5" height="5" rx="1"/><path d="M6 10v3.5h5"/>
  </svg>`,
  inputs: {
    parent: input(either, null, "The transform that leads."),
    child: input(either, null, "The transform that is carried along."),
    position: input(follows, true, "Whether the child moves along."),
    rotation: input(follows, true, "Whether the child turns along."),
    scale: input(follows, true, "Whether the child grows along."),
  },
  outputs() {
    const wired = ["parent", "child"].flatMap(key => typeOf<Kind>(key) ?? []), [a, b = [2]] = (wired.length ? wired : [either]).map(depths);
    const all = [...new Set(a.flatMap(m => b.map(n => n > m ? n : m)))];
    return {
      transform: output(spread(all, n => transform(n)), "Where the child ends up, how it is turned and how large it is."),
      position: output(spread(all, n => vector(n)), "Where the child ends up."),
    };
  },
  execute(given) {
    const held = hold(given);
    return held && finite(held) ? { transform: held, position: held.origin } : null;
  },
  display({ parent, position }, { transform }) {
    return plate(
      linkage(parent, transform, !!position), field(">position").ports({ output: "position" }),
      field("position"), field("rotation"), field("scale"),
    );
  },
});
