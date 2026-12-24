import { gp, instruments, ui } from "@gemma/core";
import { projectLine, trim, unproject } from "./view.js";

export const finderSize = { width: 284, height: 158 };
const { ivory } = instruments;
const ground = "#2b4a47", lines = "#4d7470";
const axisColors = ["#ff9386", "#8fdc9c", "#8cc0ff"];

export const nice = n => {
  const power = 10 ** Math.floor(Math.log10(n) + 1e-9), digit = n / power;
  return Number((power * [1, 2, 5, 10].find(step => digit <= step * (1 + 1e-9))).toPrecision(1));
};

export function crop(points, planes) {
  for (const plane of planes) points = points.flatMap((a, i) => {
    const b = points[(i + 1) % points.length], from = plane(a), to = plane(b);
    const cut = from < 0 !== to < 0 ? [a.map((n, k) => n + (b[k] - n) * from / (from - to))] : [];
    return from < 0 ? cut : [a, ...cut];
  });
  return points;
}
export const box = (x, y, width, height) =>
  [([px]) => px - x, ([, py]) => py - y, ([px]) => x + width - px, ([, py]) => y + height - py];

const round = n => Math.round(n * 100) / 100;
export const polyline = points => "M" + points.map(p => p.map(round).join(" ")).join("L");

export function mount(camera, { x, y, width, height, margin = 12 }) {
  const [fw, fh] = camera.frame;
  const scale = Math.min((width - 2 * margin) / fw, (height - 2 * margin) / fh);
  const w = Math.max(1, fw * scale), h = Math.max(1, fh * scale);
  const left = x + (width - w) / 2, top = y + (height - h) / 2;
  return {
    left, top, w, h, scale,
    at: ([px, py]) => [left + px * scale, top + py * scale],
    from: ([gx, gy]) => [(gx - left) / scale, (gy - top) / scale],
  };
}

export function finder(p, camera, { x = 0, y = 0, width, height, margin = 12, fault }, scene) {
  const { draw, path, line, text } = p;
  p.well(x, y, width, height);
  const inner = [x + 3, y + 3, width - 6, height - 6], edge = box(...inner);
  if (!camera) {
    const [cx, cy] = [x + width / 2, y + height / 2];
    text(cx, cy + 5, fault, instruments.low, 14, "middle", width - 24);
    return;
  }
  const view = mount(camera, { x, y, width, height, margin });
  const sight = (a, b) => {
    const seen = projectLine(camera, a, b)?.map(view.at);
    return seen && trim(...seen, edge);
  };

  const side = -Math.sign(camera.eye[1]), [left, top, w, h] = inner;
  const rise = at => unproject(camera, at, 1)[1] - unproject(camera, at, 0)[1];
  const corners = [[left, top], [left + w, top], [left + w, top + h], [left, top + h]];
  const floor = side ? crop(corners, [at => side * rise(view.from(at)) - 1e-9]) : [];
  if (floor.length > 2) draw.path(polyline(floor) + "Z", { fill: ground });

  const step = nice(camera.height / 8), aim = camera.eye.map((n, i) => n + camera.forward[i] * camera.distance);
  const [ox, oz] = [aim[0], aim[2]].map(n => Math.round(n / step) * step);
  let grid = "";
  for (let i = -12; i <= 12; i++) for (const [a, b] of [
    [[ox + i * step, 0, oz - 12 * step], [ox + i * step, 0, oz + 12 * step]],
    [[ox - 12 * step, 0, oz + i * step], [ox + 12 * step, 0, oz + i * step]],
  ]) {
    const seen = sight(a, b);
    if (seen) grid += polyline(seen);
  }
  if (grid) path(grid, lines, 0.8);

  const reach = nice(camera.height / 5);
  ["X", "Y", "Z"].forEach((name, i) => {
    const tip = [0, 0, 0];
    tip[i] = reach;
    const seen = sight([0, 0, 0], tip);
    if (!seen) return;
    line(...seen[0], ...seen[1], axisColors[i], 1.8);
    const beyond = sight(tip, tip.map(n => n * 1.3));
    if (beyond) text(beyond[1][0], beyond[1][1] + 4, name, axisColors[i], 11);
  });
  const tools = { ...view, sight, inner };
  scene?.(tools);

  const shade = (...at) => at[2] > 0 && at[3] > 0 && draw.rect(...at, { fill: "#0a1113a8" });
  shade(left, top, w, view.top - top);
  shade(left, view.top + view.h, w, top + h - view.top - view.h);
  shade(left, view.top, view.left - left, view.h);
  shade(view.left + view.w, view.top, left + w - view.left - view.w, view.h);
  const [l, t, r, b] = [view.left, view.top, view.left + view.w, view.top + view.h];
  path(`M${l} ${t}H${r}V${b}H${l}Z`, ivory + "50", 0.8);
  const c = Math.min(9, view.w / 3, view.h / 3);
  path(`M${l} ${t + c}V${t}H${l + c}M${r - c} ${t}H${r}V${t + c}M${r} ${b - c}V${b}H${r - c}M${l + c} ${b}H${l}V${b - c}`, ivory, 1.6);
  return tools;
}

export const legend = "#424b50";
export const caption = (name, y) => gp.column().absolute().left(0).top(y - 14).height(28).justifyCenter()
  .children(name.split("\n").map(line => gp.row().height(15).child(gp.text(line).fontSize(13).color(legend))));

export function shut(input, label) {
  const width = 174, height = 28;
  const window = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.shutter(3, 3, width - 6, height - 6, { slat: 5.5 });
  });
  return ui.ports(ui.fill({ width, height, label }, window), { input, role: "optional" });
}
