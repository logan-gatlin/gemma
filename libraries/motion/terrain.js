import { gp, instruments, ui } from "@gemma/core";
import { perlin } from "./perlin.js";

const width = 212, height = 92, middle = width / 2, unit = 48, pitch = 2;
const top = 16, bottom = height - 16;
const round = n => Math.round(n * 100) / 100;
const y = level => round(bottom - (bottom - top) * level);

export function terrain(context, { place, detail, seed }) {
  const { face } = instruments, driven = context.ports.place.connected, level = context.output("value");
  const [at, ...rest] = place ?? [];
  const frame = face(width, height, p => p.opening(0, 0, width, height));
  const paper = face(width, height, p => {
    const { path, draw } = p;
    p.tape(0, 4, width, height - 8, { pitch: unit / 4, origin: round(middle - (at ?? 0) % 1 * unit) });
    path(`M1 ${top}H${width - 1}M1 ${bottom}H${width - 1}`, "#5f97a870", 0.9);
    if (level === null) return;
    const step = pitch / unit, first = Math.ceil((at - middle / unit) / step), count = Math.floor(width / pitch);
    let line = "";
    for (let i = 0; i <= count; i++) {
      const spot = (first + i) * step;
      line += (i ? "L" : "M") + round(middle + (spot - at) * unit) + " " + y(perlin([spot, ...rest], Math.max(0, Math.min(1, detail)), Math.floor(seed)));
    }
    draw.path(line + `L${width - 1} ${bottom}L1 ${bottom}Z`, { fill: "#1b957926" });
    path(line, "#167863", 2.2);
  });
  const works = face(width, height, p => {
    p.lip(0, 0, width, height, { ends: 7 });
    if (level === null) return;
    p.line(middle, 3, middle, height - 3, "#c9371c", 1.4);
    p.draw.circle(middle, y(level), 5, { fill: "#8c1f0c" });
    p.draw.circle(middle, y(level), 4, { fill: "#ed432c" });
  });
  const strip = gp.div().absolute().left(-1).top(-1).size(width, height).child(paper);
  const window = gp.div().sizeFull().relative().child(frame)
    .child(gp.div().absolute().inset(1).overflowHidden().child(strip))
    .child(gp.div().absolute().inset(0).child(works));
  if (!driven) window.cursor("grab").onDrag(ui.action("slide"));
  return ui.ports(ui.fixed(width, height, window), { input: "place", output: "value" });
}
terrain.slide = ({ start, dx, shift }) => ({ place: Math.round((start.place - dx * width / unit * (shift ? 0.1 : 1)) * 1000) / 1000 });
