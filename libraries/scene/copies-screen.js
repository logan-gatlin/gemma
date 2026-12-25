import { gp, instruments, mediaError, ui, vectors } from "@gemma/core";
import { picture } from "@gemma/graphics/board.js";
import { front, orbit, scaleBar } from "./orbit.js";
import { frameOf, height, width } from "./portrait.js";
import { tag } from "./table.js";

const { abs, ceil, floor, max, min, sign } = Math, { dot, minus } = vectors;

const layer = paint => instruments.face(width, height, paint).absolute().inset(0);
const glass = (...layers) => ui.fixed(width, height, gp.div().sizeFull().relative().children(layers.filter(Boolean)));

const placing = ({ center, scale }, { right, up }) => point => {
  const away = minus(point, center);
  return [width / 2 + scale * dot(away, right), height / 2 - scale * dot(away, up)];
};

function ground({ path }, { center, half, scale }, { toward }, at, level) {
  const step = gp.roundUp(12 / scale);
  if (2 * min(half[0], half[2]) < step || abs(toward[1]) < 0.01) return;
  const [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const between = (from, to) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  const lines = [...between(x0, x1).map(x => [[x, level, z0], [x, level, z1]]), ...between(z0, z1).map(z => [[x0, level, z], [x1, level, z]])];
  path(lines.map(line => gp.trail(line.map(at))).join(""), "#3a5a58", 0.8);
}

const plate = [54, 18], beside = x => x + (x > width / 2 ? -46 : 46);
function cornerOf({ center, half }, { toward, up }, at, level) {
  if (up[1] < 0.2) return null;
  return at([center[0] + sign(toward[0]) * half[0], level, center[2] + sign(toward[2]) * half[2]]);
}
function edge({ path }, { center, half }, at, { level, locked }) {
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]) => [center[0] + x * half[0], level, center[2] + z * half[2]]);
  path(gp.trail(corners.map(at), true), locked ? instruments.mint : instruments.amber, 1.4);
}
function knob(p, [x, y], { level, locked }) {
  const { amber, axisInk, mint } = instruments;
  if (locked) p.bead([x, y], 6.5, true, mint);
  else {
    for (const side of [-1, 1]) p.path(`M${x - 4} ${y + 10 * side}l4 ${4 * side}l4 ${-4 * side}`, amber, 1.6);
    p.disc(x, y, 6.5, "brass");
  }
  tag(p, [beside(x), y + 5], plate[0], level, { ink: axisInk[1], locked });
}
const gripsAt = ([x, y], unit, locked) => [[[x, y]], [[beside(x), y + 5], plate]]
  .map(([at, size]) => instruments.grip(at, !locked && "lift", { unit }, size).cursor("ns-resize"));
export const lifted = ({ start, dy, data: { unit }, moved }) => ({ floor: moved(start.floor, -dy, unit, { stops: [0] }) });

function calm({ center, scale, view }, hold) {
  const fresh = { center, scale, view }, kept = hold(fresh, old => old.view.every((n, i) => n === view[i])), ms = kept === fresh ? 300 : 0;
  return {
    scale: scale * instruments.travel("zoom", kept.scale / scale, ms),
    center: center.map((n, i) => n + instruments.travel("shift" + i, kept.center[i] - n, ms)),
  };
}

export function solidScreen(told, { veiled, error, floor, hold } = {}) {
  const eye = told?.view && orbit(told.view), fault = error ?? (told?.picture && mediaError(told.picture));
  const frame = eye && hold ? calm(told, hold) : told, at = eye && placing(frame, eye);
  const near = !floor || eye && abs(floor.level - told.center[1]) <= told.half[1] * (1 + 1e-9), corner = floor && near && !fault && eye ? cornerOf(told, eye, at, floor.level) : null;
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault);
    if (!eye) return p.note("—");
    if (near) ground(p, { ...told, scale: frame.scale }, eye, at, floor?.level ?? 0);
    if (corner) edge(p, told, at, floor);
    const [x, y] = at(told.center), share = frame.scale / told.scale;
    if (told.picture) p.picture(told.picture, x - share * width / 2, y - share * height / 2, share * width, share * height);
    if (told.dots) p.draw.path(told.dots.map(at).map(([x, y]) => `M${x - 1.2} ${y}a1.2 1.2 0 1 1 2.4 0a1.2 1.2 0 1 1-2.4 0Z`).join(""), { fill: instruments.ivory });
    if (veiled) p.veil();
    if (corner) knob(p, corner, floor);
    scaleBar(p, frame.scale, instruments.low);
    [0, 1, 2].forEach(axis => p.line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], instruments.axisGlow[axis], 2));
  }).onDrag(ui.action("look"), { follows: true });
  if (!corner) return ui.fixed(width, height, face);
  const grips = gripsAt(corner, 1 / (frame.scale * eye.up[1]), floor.locked);
  return ui.fixed(width, height, gp.div().sizeFull().relative().overflowHidden().child(face.absolute().inset(0)).children(grips));
}

export function flatScreen({ copies, extent, fault }) {
  const { center, scale } = frameOf(extent, front);
  return glass(layer(p => {
    p.opening(0, 0, width, height);
    p.draw.checks(1, 1, width - 2, height - 2, 10);
  }), copies && picture([copies], { width, height }, { scale, center }), layer(p => {
    p.lip(0, 0, width, height, { ends: 5 });
    if (fault) return instruments.complain(p, fault);
    if (!copies?.layers.length) return p.note("—", { color: instruments.ink });
    scaleBar(p, scale, instruments.ink);
  }));
}
