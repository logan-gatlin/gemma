import { gp, instruments, ui, type Vector2 } from "@gemma/core";
import { wrapped } from "@gemma/core/internal.ts";

const width = 212, height = 106, middle = 45, amplitude = 29, left = 78, limit = 1.6, unit = amplitude / limit;
const pen = (width + left) / 2, turn = 0.8 * (width - left), reach = pen - left, cx = 35, rim = 34, steps = 96;
const labels = ["0", "90", "180", "270"], divisions = labels.length;
export interface Linkage { readonly ahead?: boolean; readonly gate?: boolean }
type Sample = (turn: number) => number | null;
const inside = (n: number | null) => n !== null && Math.abs(n) <= limit;

const point = (t: number, r: number, ahead?: boolean): Vector2 => {
  const a = 2 * Math.PI * (t + (ahead ? 0.25 : 0));
  return [cx + r * Math.cos(a), middle - r * Math.sin(a)];
};

const dial = (ahead?: boolean) => instruments.face(width, height, p => {
  p.opening(left, 0, width - left, height);
  p.disc(cx, middle, rim, "steel");
  p.draw.circle(cx, middle, rim - 3, { fill: gp.linear("#f4f7f5", "#cbd3d4") });
  p.draw.circle(cx, middle, unit, { stroke: "#5d6a6e70", strokeWidth: 1 });
  let marks = "";
  for (let i = 1; i < 24; i++) marks += gp.trail([point(i / 24, i % 6 ? 27.5 : 24.5, ahead), point(i / 24, 30, ahead)]);
  p.path(marks, "#5d6a6e", 1);
  p.draw.path(gp.trail([[0, 21], [0.024, 30], [-0.024, 30]].map(([t, r]) => point(t, r, ahead)), true), { fill: instruments.ink });
});

const strip = (sample: Sample, color: string, x: (turn: number) => number, from: number, to: number) => instruments.face(width, height, ({ path, text, tape }) => {
  const { ink, tint } = instruments;
  tape(left, 4, width - left, height - 8, { pitch: turn / 9, origin: x(0) });
  let grid = "", ticks = "", poles = "";
  for (let i = Math.ceil(from * 16); i <= to * 16; i++) grid += `M${x(i / 16)} ${middle - amplitude - 3}V${middle + amplitude + 3}`;
  for (let i = -3; i <= 3; i++) grid += `M${left} ${middle + i * unit / 2}H${width}`;
  path(grid, "#5f97a83d", 0.8);
  for (let i = Math.floor(from * divisions); i <= Math.ceil(to * divisions); i++) {
    const t = wrapped(i, divisions) / divisions, at = x(i / divisions);
    if (sample(t) !== null) ticks += `M${at} ${middle - 2.5}v5`;
    else for (let top = middle - amplitude - 2; top < middle + amplitude + 1; top += 6) poles += `M${at} ${top}v2.6`;
    const name = labels[wrapped(i, divisions)], room = Math.min(at - left, width - at) - 3 * name.length;
    if (room > -6) text(name, at, 91, gp.fade(ink, 1 + room / 6), 10.5, "middle", 32, false);
  }
  path(`M${left} ${middle}H${width}` + ticks, "#5c6f76", 1.1);
  if (poles) path(poles, "#8a7f6b", 1);
  const edge = (within: number, beyond: number) => {
    for (let i = 0; i < 16; i++) {
      const half = (within + beyond) / 2;
      if (inside(sample(half))) within = half;
      else beyond = half;
    }
    return within;
  };
  const dot = (t: number) => gp.point([x(t), middle - amplitude * (sample(t) ?? 0) / limit]), first = Math.floor(from * steps);
  let d = "", drawing = false;
  for (let i = first; i <= Math.ceil(to * steps); i++) {
    const t = i / steps, on = inside(sample(t));
    if (on && !drawing) d += "M" + (i > first ? dot(edge(t, t - 1 / steps)) + "L" : "") + dot(t);
    else if (on) d += "L" + dot(t);
    else if (drawing) d += "L" + dot(edge(t - 1 / steps, t));
    drawing = on;
  }
  if (d) path(d, tint(color, -0.4), 2.4);
});

const works = (now: number, reading: number | null, down: boolean, { ahead, gate: geared }: Linkage, fault: string | null) => instruments.face(width, height, p => {
  const { draw, line } = p, { linear } = gp, stop = amplitude + 4;
  p.lip(left, 0, width - left, height, { ends: 7 });
  const y = middle - (reading !== null ? Math.max(-stop, Math.min(stop, reading * unit)) : stop), corner = point(now, unit, ahead);
  const [ux, uy] = [(corner[0] - cx) / unit, (corner[1] - middle) / unit];
  p.rod(corner[0] - 26 * uy, corner[1] + 26 * ux, corner[0] + 26 * uy, corner[1] - 26 * ux, 4, "brass");
  p.rod(...point(now, -33, ahead), ...point(now, 33, ahead), 4, "brass");
  p.disc(cx, middle, 4, "steel", { shadow: false });
  const gate = geared ? cx + unit : 4.5, guide = cx + rim + 3.4, ends = [middle - stop - 7, middle + stop + 7];
  for (const end of ends) p.rod(3, end, guide, end, 2.6);
  p.rod(gate, ends[0], gate, ends[1], 3.4);
  for (const end of ends) {
    draw.rect(gate - 4.5, end - 3, 9, 6, { radius: 1.8, fill: "#39454a" });
    draw.rect(gate - 3.8, end - 2.4, 7.6, 4.6, { radius: 1.4, fill: linear("#fbfcfb", "#98a4a8") });
  }
  p.rod(guide, ends[0], guide, ends[1], 3.4);
  draw.rect(cx - rim, y - 6, 2 * rim, 12, { radius: 6, stroke: "#0b101330", strokeWidth: 4.4 });
  draw.rect(cx - rim, y - 6.5, 2 * rim, 12, { radius: 6, stroke: "#39454a", strokeWidth: 3.8 });
  draw.rect(cx - rim + 0.8, y - 5.7, 2 * rim - 1.6, 10.4, { radius: 5.2, stroke: "#c3cccd", strokeWidth: 2.2 });
  p.disc(geared ? gate : corner[0], y - 0.5, 3.4, "brass", { shadow: false });
  line(cx - rim + 6, y - 5.2, cx + rim - 6, y - 5.2, "#f9fcfb", 0.9);
  p.rod(cx + rim - 1, y, pen, y, 4);
  draw.rect(guide - 3.6, y - 5.5, 7.2, 11, { radius: 2.5, fill: "#39454a", shadow: p.cast(1.2) });
  draw.rect(guide - 2.9, y - 4.9, 5.8, 9.6, { radius: 2, fill: linear("#fbfcfb", "#98a4a8") });
  p.disc(pen, y, 6.8, "steel");
  draw.circle(pen, y, 4.6, { fill: "#20282b" });
  if (down) {
    draw.circle(pen, y, 4, { fill: linear("#ff8d75", "#d3260f") });
    draw.circle(pen - 1, y - 1.4, 1.1, { fill: "#ffffffc0" });
  }
  if (fault) instruments.complain(p, fault, width - left, height, left);
});

interface Reading { readonly color: string; readonly phase: number | null; readonly value: number | null; readonly linkage: Linkage; readonly fault: string | null }
export function recorder(sample: Sample, { color, phase, value, linkage, fault }: Reading) {
  const now = phase ?? 0.5, down = phase !== null && value !== null;
  const x = (t: number) => Math.round(100 * (pen + (t - now) * turn)) / 100;
  const paper = strip(sample, color, x, now - reach / turn, now + reach / turn);
  const slot = ui.fixed(width, height, gp.div().sizeFull().relative().child(dial(linkage.ahead))
    .child(gp.div().absolute().left(left + 1).top(1).size(width - 2 - left, height - 2).overflowHidden()
      .child(gp.div().absolute().left(-left - 1).top(-1).size(width, height).child(paper)))
    .child(gp.div().absolute().inset(0).child(works(now, down ? value : phase === null ? sample(now) : null, down, linkage, fault))));
  return instruments.mount(slot, { angle: middle }, { result: middle });
}
