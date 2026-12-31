import { gp, type Vector2 } from "@gemma/core";
import { clamp, wrapped } from "@gemma/core/internal.ts";
import { canvas, type Pen } from "@gemma/ui";

const width = 234, height = 114, cx = 38, middle = 49, left = 84, pen = (left + width) / 2, turn = 120, unit = 17, reach = 2;
type Sample = (degrees: number) => number | null;

function paper(p: Pen, sample: Sample, angle: number, color: string) {
  const x = (degrees: number) => pen + (degrees - angle) * turn / 360, edge = (width - left) * 180 / turn;
  let grid = "", poles = "", marks = "", trace = "";
  for (let i = -3; i <= 3; i++) grid += `M${left} ${middle + i * unit / 2}H${width}`;
  for (let i = Math.ceil((angle - edge) / 22.5); i <= (angle + edge) / 22.5; i++) {
    const degrees = i * 22.5, at = x(degrees), wrappedAngle = wrapped(degrees, 360);
    grid += `M${at} 14V84`;
    if (i % 4) continue;
    if (sample(wrappedAngle) === null) for (let y = 14; y < 84; y += 6) poles += `M${at} ${y}v2.6`;
    else marks += `M${at} ${middle - 3}v6`;
    if (Math.abs(at - pen) < (width - left) / 2 - 10) p.show(String(wrappedAngle), at, 93, undefined, undefined, { size: 11 });
  }
  for (let i = Math.ceil((angle - edge) / 36); i <= (angle + edge) / 36; i++) {
    const at = x(i * 36);
    for (const y of [8, height - 8]) p.circle(at, y, 1.9, "#222b2b");
  }
  p.path(grid, { stroke: "#5f97a83d" });
  p.path(`M${left} ${middle}H${width}` + marks, { stroke: "quiet", width: 1.1 });
  if (poles) p.path(poles, { stroke: "faint" });
  let drawing = false;
  for (let i = Math.floor((angle - edge) / 2); i <= Math.ceil((angle + edge) / 2); i++) {
    const value = sample(i * 2);
    if (value !== null && Math.abs(value) <= reach) {
      trace += (drawing ? "L" : "M") + gp.point([x(i * 2), middle - unit * value]);
      drawing = true;
    } else drawing = false;
  }
  p.path(trace, { stroke: color, width: 2.2 });
}

export function recorder(op: string, angle: number | undefined, result: number | undefined, sample: Sample, color: string) {
  const now = angle === undefined ? 180 : wrapped(angle, 360), reading = angle === undefined ? sample(now) : result;
  const radians = (now + (op === "Cos" ? 90 : 0)) * Math.PI / 180, dx = Math.cos(radians), dy = -Math.sin(radians);
  const point = (distance: number): Vector2 => [cx + dx * distance, middle + dy * distance];
  return canvas(width, height, p => {
    p.rect(left, 0, width - left, height, "hole");
    p.rect(left + 2, 2, width - left - 4, height - 4, "paper", () => paper(p, sample, now, color));
    p.circle(cx, middle, 35, { fill: "steel", lift: 1.5 });
    p.circle(cx, middle, 32, ["#f4f7f5", "#cbd3d4"]);
    p.circle(cx, middle, unit, { stroke: "faint" });
    for (let i = 0; i < 24; i++) {
      const a = i * Math.PI / 12, tick = (r: number): Vector2 => [cx + r * Math.cos(a), middle + r * Math.sin(a)];
      p.path([tick(i % 6 ? 28 : 25), tick(31)], { stroke: "quiet" });
    }
    const y = middle - unit * clamp(reading ?? reach, -reach, reach), gate = op === "Tan" ? cx + unit : 5;
    const distance = op === "Tan" && reading != null && Math.abs(reading) <= reach ? unit / dx : 32;
    p.path([point(Math.min(-32, distance)), point(Math.max(32, distance))], { stroke: "brass", width: 4 });
    p.circle(cx, middle, 4, "steel");
    for (const end of [6, 92]) p.path([[4, end], [76, end]], { stroke: "steel", width: 3 });
    for (const x of [gate, 76]) p.path([[x, 6], [x, 92]], { stroke: "steel", width: 3.5 });
    p.rect(4, y - 5, 68, 10, { radius: 5, stroke: "#39454a", width: 4 });
    p.rect(4, y - 5, 68, 10, { radius: 5, stroke: "#c3cccd", width: 2 });
    p.circle(op === "Tan" ? gate : point(unit)[0], y, 3.6, "brass");
    p.path([[72, y], [pen, y]], { stroke: "steel", width: 4 });
    p.rect(72, y - 6, 8, 12, { fill: "steel", radius: 2 });
    p.circle(pen, y, 7, { fill: "steel", lift: 1.5 });
    p.circle(pen, y, 4.5, result == null ? "#1b2528" : ["#ff8d75", "#d3260f"]);
    if (angle !== undefined && result == null) p.show(null, left, 0, width - left, height);
  });
}
