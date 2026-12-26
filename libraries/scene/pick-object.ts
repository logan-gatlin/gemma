import { boolean, clamp, gp, input, instruments, keysOf, mediaError, node, number, output, ui, variadic, vector, type Vector2, type Vector3 } from "@gemma/core";
import { countsOf, mount, thingRows } from "./panels.ts";
import { paint } from "./painting.ts";
import { hitOf, mark, pick, type Hit, type Pick as Asked } from "./picking.ts";
import { sized } from "./portrait.ts";
import { calledIn, lightFrom, standard, thingsOf, thingsShape, type Light, type Things } from "./shapes.ts";
import { cameraShape, plain, type Camera } from "./view.ts";

const pane = 284, glass = 176, line = instruments.jack, white: Vector3 = [1, 1, 1];
const lamps: readonly Light[] = [{ toward: lightFrom(-20, 50), color: white, intensity: 0.8 }, { color: white, intensity: 0.2 }];
const lit: Vector3 = [0.02, 0.6, 0.35], missed: { readonly [K in keyof Hit]: K extends "over" ? boolean : Hit[K] | null } = { object: null, item: null, copy: null, position: null, over: false };

type Framed = Pick<Camera, "frame">;
const roomOf = ({ frame }: Framed, size: Vector2 | null) => size ?? frame;
function spotOf(camera: Framed, position: Vector2, size: Vector2 | null): Vector2 {
  const [wide, high] = roomOf(camera, size), [width, height] = camera.frame;
  return [(0.5 + position[0] / wide) * width, (0.5 - position[1] / high) * height];
}
const viewOf = (camera: Framed) => mount(camera, { x: 0, y: 0, width: pane, height: glass, margin: 6 });
const isWithin = ({ frame }: Framed, spot: Vector2) => spot.every((n, i) => n >= 0 && n <= frame[i]);

function shown(camera: Camera, object: readonly (Things | null)[], hit: Hit | null) {
  const { w, h } = viewOf(camera), { image } = paint(camera, sized({ width: w, height: h }), thingsOf(object), lamps, standard, calledIn(object, 0));
  return hit ? mark(image, camera, object, hit, lit) : image;
}

export default node({
  name: "Pick Object",
  description: "Find which object, and which of its copies, lies under a point of the picture a camera sees",
  tags: ["raycast", "ray cast", "ray", "hover", "render pick", "picking", "mouse", "pointer", "cursor", "interactive", "click", "touch", "select",
    "hit test", "under the mouse", "3d", "scene", "camera"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9.5 14.6 7.2 15.9 1.8 12.8V6.6l5.4-3.1 5.4 3.1M1.8 6.6l5.4 3.1M7.2 9.7v6.2"/><path d="M9.6 7.4 16.4 10.8 13.3 11.8 12.2 14.9Z" fill="currentColor"/>
  </svg>`,
  types: {} as { state: { readonly asked?: Asked | null; readonly hit?: Hit | null } | null; report: ReturnType<typeof countsOf> },
  remembers: true,
  everyTick: true,
  inputs: {
    camera: input(cameraShape, null, "The camera to look through.", { role: "override" }),
    object: variadic(thingsShape, null, "A mesh, dots, lines or a list of objects to choose among."),
    position: input(vector(2), [0, 0], "The point in the picture to look under, such as the mouse."),
    size: input(vector(2), null, "The size of the window that the position belongs to, such as the one that Pointer gives.", { role: "optional" }),
  },
  labels: { inputs: { object: (i, count) => count > 1 ? "Object " + i : "Object" } },
  outputs: {
    object: output(number(), "Which object input holds what lies under the point, counted from 0."),
    item: output(number(), "Which item in the list of that input lies under the point, counted from 0."),
    copy: output(number(), "Which copy of that item lies under the point, counted from 0."),
    position: output(vector(3), "The place in space that was hit."),
    over: output(boolean(), "Whether there is an object under the point."),
  },
  execute({ inputs, connected, changed, previous, saveState, report, rest }) {
    const { object, position, size } = inputs, camera = connected.includes("camera") ? inputs.camera : plain;
    report(countsOf(object));
    if (!camera || !position || !object.some(things => !!things) || connected.includes("size") && !size) return saveState(null), null;
    const before = previous?.state, hit = before?.hit ?? (before?.asked ? hitOf(before.asked) : null);
    const spot = spotOf(camera, position, size), anew = !before || keysOf(inputs).some(changed);
    const asked = anew && isWithin(camera, spot) ? pick(camera, object, spot, calledIn(object, 0)) : null;
    saveState(anew ? { asked } : { hit });
    if (!anew) rest();
    return hit ?? missed;
  },
  preview({ inputs: { camera, object }, outputs, connected }) {
    const through = connected.includes("camera") ? camera : plain;
    return through && object.some(things => !!things) ? shown(through, object, outputs.over ? outputs as Hit : null) : null;
  },
  actions: {
    aim({ inputs, connected, x, y, settled }) {
      const { frame } = connected.includes("camera") ? inputs.camera ?? plain : plain, { left, top, w, h } = viewOf({ frame });
      const [wide, high] = roomOf({ frame }, inputs.size), place = (way: number, long: number, room: number) => settled(clamp(way, -long / 2, long / 2) * room / long, room / long, [0]);
      const position: Vector2 = [place(x - left - w / 2, w, wide), place(top + h / 2 - y, h, high)];
      return { position };
    },
  },
  display(context) {
    const { ports, outputs, preview, error } = context, camera = ports.camera.connected ? ports.camera.value : plain, size = ports.size.value;
    const free = !ports.position.connected, position = instruments.sample(context, "position"), hit = outputs.over;
    const picture = camera && preview, fault = error ?? (picture && mediaError(picture));
    const face = instruments.face(pane, glass, p => {
      p.well(0, 0, pane, glass);
      if (fault) return instruments.complain(p, fault);
      if (!picture) return p.note("—");
      const { left, top, w, h, at } = viewOf(camera);
      p.picture(picture, left, top, w, h, { backed: true });
      if (!position) return;
      const [x, y] = at(spotOf(camera, position, size)), color = free ? instruments.amber : instruments.mint, gap = 7;
      if (x < left || x > left + w || y < top || y > top + h) return;
      const cross = `M${left} ${y}H${Math.max(left, x - gap)}M${Math.min(left + w, x + gap)} ${y}H${left + w}M${x} ${top}V${Math.max(top, y - gap)}M${x} ${Math.min(top + h, y + gap)}V${top + h}`;
      p.guide(cross, color, 1.2);
      p.guide(gp.oval([x, y], gap), hit ? instruments.mint : color, 1.8);
      if (hit) p.draw.circle(x, y, 2.4, { fill: instruments.mint, stroke: "#0b1013b0" });
    });
    if (picture && !fault) face.cursor("crosshair").onDrag(free && ui.action("aim"), { follows: true });
    return [
      instruments.mount(ui.fixed(pane, glass, face), Object.fromEntries(["camera", "position", "size"].map((name, i) => [name, glass / 2 + (i - 1) * line])), { position: glass / 2 }),
      thingRows(ports.object, context.report),
      ui.column((["object", "item", "copy", "over"] as const).map(name => ui.ports(ui.readout(outputs[name], { format: "integer" }), { output: name })), { gap: "joined" }),
    ];
  },
});
