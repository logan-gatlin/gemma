import { gp, instruments, mediaError, ui, vectors } from "@gemma/core";
import { picture } from "@gemma/graphics/board.js";
import { front, orbit, scaleBar, turned } from "./orbit.js";
import { frameOf, height, width } from "./portrait.js";

const { ceil, floor, max } = Math, { dot, minus } = vectors;
export const lookAround = drag => turned(drag, [width, height]);

const layer = paint => instruments.face(width, height, paint).absolute().inset(0);
const glass = (...layers) => ui.fixed(width, height, gp.div().sizeFull().relative().children(layers.filter(Boolean)));

function ground({ path }, { center, half, scale }, { right, up }) {
  const step = gp.roundUp(12 / scale), [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const at = point => {
    const away = minus(point, center);
    return [width / 2 + scale * dot(away, right), height / 2 - scale * dot(away, up)];
  };
  const between = (from, to) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  const lines = [...between(x0, x1).map(x => [[x, 0, z0], [x, 0, z1]]), ...between(z0, z1).map(z => [[x0, 0, z], [x1, 0, z]])];
  path(lines.map(line => gp.trail(line.map(at))).join(""), "#3a5a58", 0.8);
}

export function solidScreen(told, { preview, error } = {}) {
  const eye = told?.view && orbit(told.view), fault = error ?? told?.fault ?? (told?.picture && mediaError(told.picture));
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault, width, height);
    if (!eye) return p.note("—");
    ground(p, told, eye);
    p.picture(told.picture, 0, 0, width, height);
    if (preview) p.veil();
    scaleBar(p, told.scale, instruments.low);
    [0, 1, 2].forEach(axis => p.line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], instruments.axisGlow[axis], 2));
  });
  return ui.fixed(width, height, face.cursor("grab").onDrag(ui.action("look")));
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
