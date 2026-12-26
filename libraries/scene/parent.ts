import { boolean, gp, input, instruments, node, output, transform, transforms, ui, union, vector, vectors, type Numbers, type Tools, type Transform, type Vector2 } from "@gemma/core";
import { depths, finite, spread } from "./placing.ts";
import { scope, type Mechanism } from "./scope.ts";
import { coordinates, whole, windowHeight } from "./table.ts";

interface Holding { readonly child: Transform | null; readonly parent: Transform | null; readonly position: boolean | null; readonly rotation: boolean | null; readonly scale: boolean | null }
const movedTo = (transform: Transform, place: (i: number) => number) => ({ ...transform, origin: transform.origin.map((_, i) => place(i)) }) as unknown as Transform;
function hold({ child, parent, position, rotation, scale }: Holding) {
  if (!child || !parent || position === null || rotation === null || scale === null) return null;
  const turn = transforms.rotation(parent), back = transforms.inverse(turn);
  const linear = movedTo(parent, () => 0);
  const carry = rotation && scale ? linear : rotation ? turn : scale && back ? transforms.join(back, linear) : null;
  const axes = carry ? transforms.join(carry, child) : child;
  const held = parent.origin.length > axes.origin.length ? transforms.solid(axes) : axes;
  const at = position ? transforms.point(parent, child.origin) : child.origin;
  return movedTo(held, i => at[i] ?? 0);
}

function linkage(parent: Transform | null, held: Transform | null, reach: number): Mechanism {
  return (p, px, tips) => {
    const { draw, line } = p;
    const a = parent && px(parent.origin), b = held && px(held.origin);
    if (!a) {
      p.path(`M${pane / 2 - 49} 62h98M${pane / 2 - 49} 68h98`, "#48605e", 1.5);
      for (const x of [pane / 2 - 49, pane / 2 + 49]) {
        draw.circle(x, 65, 14, { fill: "#162629", stroke: "#627d79", strokeWidth: 2 });
        draw.circle(x, 65, 5, { stroke: "#627d79", strokeWidth: 1.5 });
      }
      return;
    }
    if (b && reach) {
      const end = vectors.mix(a, b, reach);
      line(...a, ...end, "#070e10", 12);
      line(...a, ...end, "#a5b7b7", 9);
      line(...a, ...end, "#405458", 4);
    }
    const plate = (of: Transform, center: Vector2, color: string, metal: "brass" | "steel") => {
      const [x, y] = center, [u, v] = tips(of).map(px).map(t => [t[0] - x, t[1] - y]);
      const at = (s: number, t: number): Vector2 => [x + u[0] * s + v[0] * t, y + u[1] * s + v[1] * t];
      const profile = [[-0.45, -0.4], [0.45, -0.4], [0.45, 0.4], [0.15, 0.4], [0, 0.22], [-0.15, 0.4], [-0.45, 0.4]];
      draw.path(gp.trail(profile.map(([s, t]) => at(s, t)), true),
        { fill: color + "65", stroke: color, strokeWidth: 1.6, round: true });
      line(x, y, ...at(0, 0.86), color, 2);
      draw.circle(...at(0, 0.86), 2.6, { fill: color });
      p.disc(x, y, 5.2, metal);
      draw.circle(x, y, 1.6, { fill: instruments.glass });
    };
    plate(parent, a, instruments.amber, "brass");
    if (held && b) plate(held, b, instruments.mint, "steel");
  };
}

const pane = 272;
const glass = (paint: (p: Tools) => void) => ui.fixed(pane, windowHeight, instruments.face(pane, windowHeight, paint));
const parts = ["position", "rotation", "scale"] as const;

export default node({
  name: "Parent",
  description: "Hold one transform by another and choose what it follows",
  tags: ["attachment", "transform", "attach", "child", "follow", "inherit", "constraint", "group", "chain", "2d", "space", "3d", "move together"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="2" width="8" height="8" rx="1.5"/><rect x="11" y="11" width="5" height="5" rx="1"/><path d="M6 10v3.5h5"/>
  </svg>`,
  inputs: {
    parent: input(union(transform(2), transform(3)), null, "The transform that leads."),
    child: input(union(transform(2), transform(3)), null, "The transform that is carried along."),
    position: input(boolean(), true, "Whether the child moves along."),
    rotation: input(boolean(), true, "Whether the child turns along."),
    scale: input(boolean(), true, "Whether the child grows along."),
  },
  outputs({ shapes, connected }) {
    const wired = (["parent", "child"] as const).filter(key => connected.includes(key)), [a, b = [2]] = (wired.length ? wired : ["parent"] as const).map(key => depths(shapes[key]));
    const all = [...new Set(a.flatMap(m => b.map(n => n > m ? n : m)))];
    return {
      transform: output(spread(all, n => transform(n)), "Where the child ends up, how it is turned and how large it is."),
      position: output(spread(all, n => vector(n)), "Where the child ends up."),
    };
  },
  execute({ inputs }) {
    const held = hold(inputs);
    return held && finite(held) ? { transform: held, position: held.origin } : null;
  },
  display(context) {
    const { ports } = context, values = instruments.samples(context, parts);
    const parent = ports.parent.value, made = hold({ ...values, parent, child: ports.child.value }), held = made && finite(made) ? made : null;
    const ways = parts.map(key => values[key]).join(), moving = held && Object.fromEntries((Object.entries(held) as [string, Numbers][])
      .map(([axis, way]) => [axis, way.map((n, i) => instruments.travel(axis + i, n, 300, ways))])) as unknown as Transform;
    const solid = (["parent", "child"] as const).some(key => ports[key].connected && depths(ports[key].shape).includes(3));
    const screen = scope({
      width: pane, frames: [parent, held].filter(frame => frame !== null), solid,
      mechanism: linkage(parent, moving, instruments.travel("reach", values.position ? 1 : 0)),
    });
    return [
      instruments.mount(screen.face, { parent: (screen.tall - instruments.jack) / 2, child: (screen.tall + instruments.jack) / 2 }),
      ui.column([
        ui.ports(glass(p => whole(p, 0, held, solid)), { output: "transform" }),
        ui.ports(glass(p => coordinates(p, 0, held?.origin, solid ? 3 : 2)), { output: "position" }),
      ]),
      ui.column(parts.map(key =>
        ui.select(key, { labels: ["Stays", "Follows"] })), { gap: "tight" }),
    ];
  },
});
