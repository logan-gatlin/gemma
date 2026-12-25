import { gp, instruments, mediaError, ui, vectors } from "@gemma/core";
import { picture } from "@gemma/graphics/board.js";
import { front, orbit, scaleBar } from "./orbit.js";
import { frameOf, height, width } from "./portrait.js";

const { abs, ceil, floor, max, sign } = Math, { dot, minus } = vectors;

const layer = paint => instruments.face(width, height, paint).absolute().inset(0);
const glass = (...layers) => ui.fixed(width, height, gp.div().sizeFull().relative().children(layers.filter(Boolean)));

const placing = ({ center, scale }, { right, up }) => point => {
  const away = minus(point, center);
  return [width / 2 + scale * dot(away, right), height / 2 - scale * dot(away, up)];
};

function ground({ path }, { center, half, scale }, at, level) {
  const step = gp.roundUp(12 / scale), [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const between = (from, to) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  const lines = [...between(x0, x1).map(x => [[x, level, z0], [x, level, z1]]), ...between(z0, z1).map(z => [[x0, level, z], [x1, level, z]])];
  path(lines.map(line => gp.trail(line.map(at))).join(""), "#3a5a58", 0.8);
}

const plate = [54, 18], beside = x => x + (x > width / 2 ? -46 : 46);
function cornerOf({ center, half }, { toward, up }, at, { level, free }) {
  if (!free || up[1] < 0.2) return null;
  return at([center[0] + sign(toward[0]) * half[0], level, center[2] + sign(toward[2]) * half[2]]);
}
function edge({ path }, { center, half }, at, level) {
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => [center[0] + x * half[0], level, center[2] + z * half[2]]);
  path(gp.trail(corners.map(at), true), instruments.amber, 1.4);
}
function knob(p, [x, y], level) {
  const [wide, tall] = plate, { amber, glass: fill, ivory } = instruments;
  for (const side of [-1, 1]) p.path(`M${x - 4} ${y + 10 * side}l4 ${4 * side}l4 ${-4 * side}`, amber, 1.6);
  p.disc(x, y, 6.5, "brass");
  p.draw.rect(beside(x) - wide / 2, y + 5 - tall / 2, wide, tall, { radius: 3, fill, stroke: amber });
  p.number(level, { x: beside(x) - wide / 2 + 5, y: y + 5, width: wide - 10, color: ivory, size: 12, digits: 4 });
}
const gripsAt = ([x, y], unit) => [[x, y, 26, 26], [beside(x), y + 5, ...plate]].map(([left, top, wide, tall]) =>
  gp.div().absolute().left(left - wide / 2).top(top - tall / 2).size(wide, tall).rounded(4).cursor("ns-resize").hover({ bg: gp.fade(instruments.amber, 0.2) })
    .onDrag(ui.action("lift", { unit })));
export const lifted = ({ start, dy, data: { unit }, settled }) => dy ? { floor: settled(start.floor - dy * unit, unit) } : {};

export function solidScreen(told, { preview, error, floor } = {}) {
  const eye = told?.view && orbit(told.view), fault = error ?? told?.fault ?? (told?.picture && mediaError(told.picture)), at = eye && placing(told, eye);
  const near = !floor || eye && abs(floor.level - told.center[1]) <= told.half[1] * (1 + 1e-9), corner = floor && near && !fault && eye ? cornerOf(told, eye, at, floor) : null;
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault, width, height);
    if (!eye) return p.note("—");
    if (near) ground(p, told, at, floor?.level ?? 0);
    if (corner) edge(p, told, at, floor.level);
    if (told.picture) p.picture(told.picture, 0, 0, width, height);
    if (told.dots) p.draw.path(told.dots.map(at).map(([x, y]) => `M${x - 1.2} ${y}a1.2 1.2 0 1 1 2.4 0a1.2 1.2 0 1 1-2.4 0Z`).join(""), { fill: instruments.ivory });
    if (preview) p.veil();
    if (corner) knob(p, corner, floor.level);
    scaleBar(p, told.scale, instruments.low);
    [0, 1, 2].forEach(axis => p.line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], instruments.axisGlow[axis], 2));
  }).cursor("grab").onDrag(ui.action("look"));
  if (!corner) return ui.fixed(width, height, face);
  const grips = gripsAt(corner, 1 / (told.scale * eye.up[1]));
  return ui.fixed(width, height, gp.div().sizeFull().relative().child(face.absolute().inset(0)).children(grips));
}

export function flatScreen({ copies, extent, fault }) {
  const { center, scale } = frameOf(extent, front), note = fault ?? (!copies?.layers.length && "—");
  return glass(layer(p => {
    p.opening(0, 0, width, height);
    p.draw.checks(1, 1, width - 2, height - 2, 10);
  }), copies && picture([copies], { width, height }, { scale, center }), layer(p => {
    p.lip(0, 0, width, height, { ends: 5 });
    if (note) return p.note(note, { color: instruments.ink });
    scaleBar(p, scale, instruments.ink);
  }));
}
