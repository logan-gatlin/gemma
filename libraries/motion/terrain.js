import { gp, instruments, ui } from "@gemma/core";
import { perlin } from "./perlin.js";

const width = 212, height = 92, middle = width / 2, unit = 48, pitch = 2;
const top = 16, bottom = height - 16;
const y = level => gp.round(bottom - (bottom - top) * level);

export const smallest = 0.001;
export const startOf = place => place !== null && typeof place === "object" ? 200 : 1;
export const level = (place, { size, detail, seed }) =>
  perlin(place.map(n => n / Math.max(smallest, size)), Math.max(0, Math.min(1, detail)), Math.floor(seed));

export function terrain(context, { place, start, ...look }) {
  const { face, mint } = instruments, locked = context.ports.place.connected, value = context.output("value");
  const [at, ...rest] = place ?? [], [ink, needle, ball] = locked ? [mint, mint, mint] : ["#167863", "#c9371c", "#ed432c"];
  const frame = face(width, height, p => p.opening(0, 0, width, height));
  const paper = face(width, height, p => {
    const { path, draw } = p;
    p.tape(0, 4, width, height - 8, { pitch: unit / 4, origin: gp.round(middle - (at ?? 0) / start % 1 * unit), locked });
    path(`M1 ${top}H${width - 1}M1 ${bottom}H${width - 1}`, "#5f97a870", 0.9);
    if (value === null) return;
    const dot = unit / start, step = pitch / dot, first = Math.ceil((at - middle / dot) / step), count = Math.floor(width / pitch);
    const line = gp.trail(Array.from({ length: count + 1 }, (_, i) => {
      const spot = (first + i) * step;
      return [middle + (spot - at) * dot, y(level([spot, ...rest], look))];
    }));
    draw.path(line + `L${width - 1} ${bottom}L1 ${bottom}Z`, { fill: gp.fade(ink, 0.15) });
    path(line, ink, 2.2);
  });
  const works = face(width, height, p => {
    p.lip(0, 0, width, height, { ends: 7 });
    if (value === null) return;
    p.line(middle, 3, middle, height - 3, needle, 1.4);
    p.draw.circle(middle, y(value), 5, { fill: gp.blend(needle, "#000000", 0.4) });
    p.draw.circle(middle, y(value), 4, { fill: ball });
  });
  const strip = gp.div().absolute().left(-1).top(-1).size(width, height).child(paper);
  const window = gp.div().sizeFull().relative().child(frame)
    .child(gp.div().absolute().inset(1).overflowHidden().child(strip))
    .child(gp.div().absolute().inset(0).child(works));
  return ui.ports(ui.fixed(width, height, window.onDrag(!locked && ui.action("slide"))), { input: "place", output: "value" });
}
terrain.slide = ({ start, dx, moved }) => ({ place: moved(start.place, -dx, 1 / unit) });
