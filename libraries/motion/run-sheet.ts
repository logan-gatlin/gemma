import { gp, instruments, ui, type Face, type Hand, type Port } from "@gemma/core";

const width = 252, height = 192;
const left = 13, right = width - 13, top = 30, bottom = height - 35, scale = height - 14;
const rowsMost = 34;

function scaleOf(total: number) {
  const step = total > 1e-9 ? gp.roundUp(total / 10) : 0.01;
  return { step, span: Math.max(1, Math.ceil(total / step)) * step };
}

type Setting = "delay" | "duration";
export interface Plan { readonly delays: readonly number[]; readonly factors: readonly number[]; readonly length: number; readonly total: number }
export interface Adjust { readonly key: Setting; readonly unit: number }
interface Sheet extends Pick<Face, "keep"> {
  readonly plan: Plan | null;
  readonly fault: string | null;
  readonly elapsed: number | null;
  readonly progress: readonly (number | null)[] | null;
  readonly ports: { readonly [K in Setting]: Port };
  readonly preview: boolean;
}

export function adjust({ start, dx, moved, data: { key, unit } }: Hand & { readonly start: { readonly [K in Setting]: number | null }; readonly data: Adjust }) {
  const from = start[key];
  return from === null ? {} : { [key]: moved(from, dx, unit, { min: key === "duration" ? 0 : undefined }) };
}

const none = { delays: [], factors: [], length: 0, total: null };

export function runSheet({ plan, fault, elapsed, progress, ports, preview, keep }: Sheet) {
  const { delays, factors, length, total } = plan ?? none;
  const { face, ink, legend, numberText, travel } = instruments, { linear } = gp;
  const count = delays.length, rows = Math.min(count, rowsMost);
  const at = Array.from({ length: rows }, (_, i) => rows === count ? i : Math.round(i * (count - 1) / (rows - 1)));
  const pitch = rows ? Math.min(25, (bottom - top) / rows) : 0, y0 = (top + bottom) / 2 - pitch * rows / 2;
  const bar = pitch * 0.72;
  const { step, span } = keep(scaleOf(total ?? 0), old => old.span >= (total ?? 0)), unit = travel("span", span) / (right - left);
  const x = (time: number) => left + time / unit;
  const bars = at.map((index, i) => ({
    start: x(delays[index]), end: x(delays[index] + length),
    y: y0 + pitch * (i + 0.5), value: progress?.[index] ?? null, factor: factors[index],
  }));
  const sheet = face(width, height, p => {
    const { draw, text, path, line } = p;
    p.opening(0, 0, width, height);
    draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: linear("#f7f3e4", "#ebe6d2") });
    for (let i = 0; i <= 10 && x(i * step) <= right + 1; i++) {
      const tick = x(i * step);
      line(tick, 19, tick, bottom + 7, "#5f97a849", 0.9);
      line(tick, 14, tick, 21, "#526968", 1.2);
    }
    line(left, 18, right, 18, "#546865", 1);
    line(left, bottom + 7, right, bottom + 7, "#546865", 1);
    for (const { start, end, y, value, factor } of bars) {
      const w = Math.max(2, end - start), radius = Math.min(3, bar / 3, w / 2);
      draw.rect(start, y - bar / 2, w, bar, { radius, fill: "#a6c6bb" });
      const filled = w * (value ?? 0);
      if (filled > 0) draw.rect(start, y - bar / 2, filled, bar, { radius: Math.min(radius, filled / 2), fill: "#1b9579" });
      if (pitch >= 12) {
        draw.rect(start, y - bar / 2, w, bar, { radius, stroke: "#305e55", strokeWidth: 1 });
        if (factor && !ports.delay.connected && w > 18) draw.circle(start + 6, y, 2, { fill: "#254d45" });
        if (!ports.duration.connected) {
          const edge = Math.max(start + 1, end - 3);
          line(edge, y - bar / 3, edge, y + bar / 3, "#284840", 2);
          if (w > 11) line(edge - 3, y - bar / 3, edge - 3, y + bar / 3, "#284840", 1);
        }
      }
    }
    if (preview) p.veil({ ground: instruments.paper });
    if (fault) instruments.complain(p, fault);
    else p.note(!count && "—", { y: (top + bottom) / 2, color: legend });
    if (total !== null) {
      text("0", left, scale + 2, ink, 12, "start");
      text(numberText(span, { format: "duration" }), right, scale + 2, ink, 12, "end", 175);
    }
    if (elapsed !== null && count) {
      const cursor = gp.round(Math.max(left, Math.min(right, x(elapsed))));
      line(cursor, 12, cursor, bottom + 7, "#c9371c", 1.8);
      path(`M${cursor - 4} ${bottom + 9}l4 -6 4 6Z`, "#c9371c", 1, "#c9371c");
    }
    p.lip(0, 0, width, height, { ends: 7 });
  });
  const root = gp.div().sizeFull().relative().child(sheet.absolute().inset(0));
  for (const { start, end, y, factor } of bars) {
    const grip = (key: Setting, begin: number, end: number, slope: number) => {
      if (!slope || end <= begin) return;
      root.child(instruments.grip([(begin + end) / 2, y], !ports[key].connected && "adjust", { key, unit: unit / slope }, [end - begin, pitch])
        .cursor(key === "duration" ? "ew-resize" : "grab"));
    };
    const cut = Math.max(start + 2, end - 10);
    grip("delay", start - 7, cut, factor);
    grip("duration", cut, end + 8, 1);
  }
  const gauge = 72, split = height - 28, middle = (top + bottom) / 2;
  const readings = face(gauge, height, p => {
    const { mint, low, dim } = instruments, edge = gauge - 15, color = preview || total === null ? dim : mint;
    p.well(0, 0, gauge, split - 3);
    p.well(0, split, gauge, height - split);
    for (const { y, value } of bars) {
      if (pitch >= 14) p.number(value, { x: 8, y, width: edge - 14, size: Math.min(13, pitch * 0.62), digits: 3, color });
      else {
        p.draw.rect(8, y - bar / 2, edge - 14, bar, { fill: "#2b3d3e" });
        if (value) p.draw.rect(8, y - bar / 2, (edge - 14) * value, bar, { fill: mint });
      }
    }
    if (bars.length) p.path(`M${edge - 2} ${bars[0].y - bar / 2}h5V${bars[bars.length - 1].y + bar / 2}h-5M${edge + 3} ${middle}H${gauge - 3}`, low, 1.4);
    else p.note("—", { y: middle });
    p.number(total, { x: 6, y: split + 14, width: gauge - 14, format: "duration", size: 14, digits: 4, color });
  });
  return ui.row([ui.fixed(width, height, root),
    ui.ports(ui.ports(ui.fixed(gauge, height, readings), { output: "progress", at: middle / height }), { output: "totalDuration", at: (split + 14) / height }),
  ], { gap: "tight" });
}
