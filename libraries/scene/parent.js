import { boolean, gp, instruments, transform, transforms, ui, union, vector } from "@gemma/core";
import { depths, finite, spread } from "./placing.js";
import { scope } from "./scope.js";
import { coordinates, point, whole, windowHeight } from "./table.js";

function hold({ child, parent, position, rotation, scale }) {
  if (!child || !parent) return null;
  const turn = transforms.rotation(parent), back = transforms.inverse(turn);
  const linear = { ...parent, origin: parent.origin.map(() => 0) };
  const carry = rotation && scale ? linear : rotation ? turn : scale ? transforms.join(back, linear) : null;
  const axes = carry ? transforms.join(carry, child) : child;
  const held = parent.origin.length > axes.origin.length ? transforms.solid(axes) : axes;
  const at = position ? transforms.point(parent, child.origin) : child.origin;
  const origin = held.origin.map((_, i) => at[i] ?? 0);
  return { ...held, origin };
}

function linkage(parent, held, coupled) {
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
    if (b && coupled) {
      line(...a, ...b, "#070e10", 12);
      line(...a, ...b, "#a5b7b7", 9);
      line(...a, ...b, "#405458", 4);
    }
    const plate = (of, center, color, metal) => {
      const [x, y] = center, [u, v] = tips(of).map(px).map(t => [t[0] - x, t[1] - y]);
      const at = (s, t) => [x + u[0] * s + v[0] * t, y + u[1] * s + v[1] * t];
      const profile = [[-0.45, -0.4], [0.45, -0.4], [0.45, 0.4], [0.15, 0.4], [0, 0.22], [-0.15, 0.4], [-0.45, 0.4]];
      draw.path("M" + profile.map(([s, t]) => point(at(s, t))).join("L") + "Z",
        { fill: color + "65", stroke: color, strokeWidth: 1.6, round: true });
      line(x, y, ...at(0, 0.86), color, 2);
      draw.circle(...at(0, 0.86), 2.6, { fill: color });
      p.disc(x, y, 5.2, metal);
      draw.circle(x, y, 1.6, { fill: "#142326" });
    };
    plate(parent, a, instruments.amber, "brass");
    if (held) plate(held, b, instruments.mint, "steel");
  };
}

const pane = 272;
const glass = paint => ui.fixed(pane, windowHeight, instruments.face(pane, windowHeight, paint));
const slot = 88, cap = 65;
function latch(key, label, on) {
  const { linear } = gp, height = 30, stroke = slot - 6 - cap;
  const face = instruments.face(slot, height, ({ draw, text }) => {
    const x = 3 + instruments.travel(key, on ? stroke : 0);
    draw.rect(0, 0, slot, height, { radius: 6, fill: linear("#737c7e", "#ffffff") });
    draw.rect(1, 1, slot - 2, height - 2, { radius: 5, fill: linear("#101517", "#363e40") });
    draw.rect(3, 3, slot - 6, height - 6, { radius: 3, fill: on ? "#17423c" : "#252c2f" });
    text(3 + stroke / 2, 19.5, "1", instruments.mint, 13);
    text(3 + cap + stroke / 2, 19.5, "0", "#c2cbcc", 13);
    draw.rect(x, 3, cap, height - 6, { radius: 4, fill: "#888a84", shadow: { y: 1, blur: 2, color: "#00000099" } });
    draw.rect(x, 3, cap, height - 8, { radius: 4, fill: linear("#fffef8", "#cdcdc5"), stroke: "#f6f5ee", strokeWidth: 0.7 });
    text(x + cap / 2, 18.5, label, instruments.ink, 12);
  });
  return ui.fixed(slot, height, face.cursor("pointer").onPress(ui.flip(key)));
}

export default {
  name: "Parent",
  description: "Hold one transform by another and choose what it follows",
  tags: ["transform", "attach", "attachment", "child", "follow", "inherit", "constraint", "group", "chain", "space", "2d", "3d"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="2" width="8" height="8" rx="1.5"/><rect x="11" y="11" width="5" height="5" rx="1"/><path d="M6 10v3.5h5"/>
  </svg>`,
  inputs: { parent: union(transform(2), transform(3)), child: union(transform(2), transform(3)) },
  config: { position: true, rotation: true, scale: true },
  validate: { position: boolean(), rotation: boolean(), scale: boolean() },
  outputs({ shapes, connected }) {
    const [a, b] = ["parent", "child"].map(key => connected.includes(key) ? depths(shapes[key]) : [2]);
    const all = [...new Set(a.flatMap(m => b.map(n => Math.max(m, n))))];
    return { transform: spread(all, transform), position: spread(all, vector) };
  },
  labels: { outputs: { transform: "World transform", position: "World position" } },
  execute({ inputs, config }) {
    const held = hold({ ...inputs, ...config });
    return held && finite(held) ? { transform: held, position: held.origin } : null;
  },
  display({ config, ports }) {
    const { parent: { value: parent }, child: { value: child } } = ports, held = hold({ parent, child, ...config });
    const solid = ["parent", "child"].some(key => ports[key].connected && depths(ports[key].shape).includes(3));
    const screen = scope({
      width: pane, frames: [...(parent ? [{ of: parent, quiet: true }] : []), ...(held ? [{ of: held }] : [])], solid,
      mechanism: linkage(parent, held, config.position),
    });
    const switches = [["position", "Position"], ["rotation", "Rotation"], ["scale", "Scale"]];
    return [
      instruments.mount(screen.face, { parent: screen.tall / 2 - 20, child: screen.tall / 2 + 20 }),
      ui.column([
        ui.ports(glass(p => whole(p, 0, held, solid)), { output: "transform" }),
        ui.ports(glass(p => coordinates(p, 0, held?.origin, solid ? 3 : 2)), { output: "position" }),
      ]),
      ui.column([
        ui.fixed(pane, 14, gp.row().sizeFull().justifyCenter().child(gp.text("Follow").fontSize(13).weight(600).color("#424b50"))),
        ui.row(switches.map(([key, label]) => latch(key, label, config[key])), { gap: "tight" }),
      ], { gap: "tight" }),
    ];
  },
};
