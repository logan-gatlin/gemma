import { boolean, clamp, input, instruments, mediaError, number, role, ui, vector } from "@gemma/core";
import { mount } from "./panels.js";
import { paint } from "./painting.js";
import { hitOf, mark, pick } from "./picking.js";
import { lightFrom, listOf, standard, thingsShape } from "./shapes.js";
import { cameraShape, plain } from "./view.js";

const pane = 284, glass = 176, line = instruments.jack, sharp = 2, white = [1, 1, 1];
const lamps = [{ toward: lightFrom(-20, 50), color: white, intensity: 0.8 }, { color: white, intensity: 0.2 }];
const lit = [0.02, 0.6, 0.35], missed = { object: null, copy: null, position: null, over: false };

const roomOf = ({ frame }, size) => size ?? frame;
const spotOf = (camera, position, size) => roomOf(camera, size).map((n, i) => (0.5 + (i ? -1 : 1) * position[i] / n) * camera.frame[i]);
const viewOf = camera => mount(camera, { x: 0, y: 0, width: pane, height: glass, margin: 6 });
const isWithin = ({ frame }, spot) => spot.every((n, i) => n >= 0 && n <= frame[i]);

function shown(camera, things, hit) {
  const { w, h } = viewOf(camera), size = { width: Math.round(w * sharp), height: Math.round(h * sharp) };
  const { image } = paint(camera, size, things, lamps, standard);
  return { picture: hit ? mark(image, camera, things, hit, lit) : image };
}

const answers = ["object", "copy", "over"], middle = row => (row + 0.5) * line;
const register = values => ui.fixed(pane, 3 * line, instruments.face(pane, 3 * line, p => {
  const { low, mint, dim, grid } = instruments, right = pane - 12;
  p.well(0, 0, pane, 3 * line);
  p.path(`M12 ${line}H${right}M12 ${2 * line}H${right}`, grid, 1);
  ["Object", "Copy", "Over"].forEach((name, row) => p.text(12, middle(row) + 5, name, low, 14, "start"));
  values.slice(0, 2).forEach((n, row) => p.text(right, middle(row) + 5, String(n ?? "—"), n === null ? dim : mint, 14, "end"));
  p.lamp(right - 7, middle(2), values[2], 6);
}));

export default {
  name: "Pick Object",
  description: "Find which object, and which of its copies, lies under a point of the picture a camera sees",
  tags: ["raycast", "ray cast", "ray", "render pick", "picking", "hover", "mouse", "pointer", "cursor", "click", "touch", "select", "hit test", "under the mouse",
    "interactive", "3d", "scene", "camera"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9.5 14.6 7.2 15.9 1.8 12.8V6.6l5.4-3.1 5.4 3.1M1.8 6.6l5.4 3.1M7.2 9.7v6.2"/><path d="M9.6 7.4 16.4 10.8 13.3 11.8 12.2 14.9Z" fill="currentColor"/>
  </svg>`,
  stateful: true,
  inputs: {
    camera: [role("override", cameraShape), "The camera to look through."],
    objects: [thingsShape, "The objects to choose among."],
    position: input(vector(2), [0, 0], "The point in the picture to look under, such as the mouse."),
    windowSize: [role("optional", vector(2)), "The size of the window that the position belongs to."],
  },
  outputs: {
    object: [number(), "Which object lies under the point, counted from 0."],
    copy: [number(), "Which copy of that object lies under the point, counted from 0."],
    position: [vector(3), "The place in space that was hit."],
    over: [boolean(), "Whether there is an object under the point."],
  },
  execute({ inputs, connected, changed, previous, saveState, report, rest }) {
    const { objects, position, windowSize } = inputs, camera = connected.includes("camera") ? inputs.camera : plain;
    if (![camera, objects, position].every(Boolean) || connected.includes("windowSize") && !windowSize) return saveState(null), report(null), null;
    const before = previous?.state, hit = before?.hit ?? (before?.asked ? hitOf(before.asked) : null);
    const things = listOf(objects), spot = spotOf(camera, position, windowSize), anew = !before || Object.keys(inputs).some(changed);
    const asked = anew && isWithin(camera, spot) ? pick(camera, things, spot) : null;
    saveState(anew ? { asked } : { hit });
    if (!anew) rest();
    report(() => shown(camera, things, hit));
    return hit ?? missed;
  },
  actions: {
    aim({ inputs, connected, x, y, settled }) {
      const { frame } = connected.includes("camera") ? inputs.camera ?? plain : plain, { left, top, w, h } = viewOf({ frame });
      const [wide, high] = roomOf({ frame }, inputs.windowSize), place = (way, long, room) => settled(clamp(way, -long / 2, long / 2) * room / long, room / long, [0]);
      return { position: [place(x - left - w / 2, w, wide), place(top + h / 2 - y, h, high)] };
    },
  },
  display(context) {
    const { ports, output, report, error } = context, camera = ports.camera.connected ? ports.camera.value : plain, size = ports.windowSize.value;
    const free = !ports.position.connected, position = instruments.sample(context, "position"), hit = output("over");
    const picture = camera && report?.picture, fault = error ?? (picture && mediaError(picture));
    const face = instruments.face(pane, glass, p => {
      p.well(0, 0, pane, glass);
      if (fault) return instruments.complain(p, fault, pane, glass);
      if (!picture) return p.note("—");
      const { left, top, w, h, at } = viewOf(camera);
      p.picture(picture, left, top, w, h, { backed: true });
      if (!position) return;
      const [x, y] = at(spotOf(camera, position, size)), color = free ? instruments.amber : instruments.ivory, gap = 7;
      if (x < left || x > left + w || y < top || y > top + h) return;
      const cross = `M${left} ${y}H${Math.max(left, x - gap)}M${Math.min(left + w, x + gap)} ${y}H${left + w}M${x} ${top}V${Math.max(top, y - gap)}M${x} ${Math.min(top + h, y + gap)}V${top + h}`;
      p.path(cross, "#0b1013b0", 3);
      p.path(cross, color, 1.2);
      p.draw.circle(x, y, gap, { stroke: "#0b1013b0", strokeWidth: 3.4 });
      p.draw.circle(x, y, gap, { stroke: hit ? instruments.mint : color, strokeWidth: 1.8 });
      if (hit) p.draw.circle(x, y, 2.4, { fill: instruments.mint, stroke: "#0b1013b0" });
    });
    if (free && picture && !fault) face.cursor("crosshair").onDrag(ui.action("aim"));
    return [
      instruments.mount(ui.fixed(pane, glass, face), Object.fromEntries(["camera", "objects", "position", "windowSize"].map((name, i) => [name, glass / 2 + (i - 1.5) * line])), { position: glass / 2 }),
      instruments.mount(register(answers.map(output)), {}, Object.fromEntries(answers.map((name, row) => [name, middle(row)]))),
    ];
  },
};
