import { gp, instruments, ui } from "@gemma/core";

const width = 252, height = 192;
const left = 13, right = width - 13, top = 30, bottom = height - 35, scale = height - 14;
const rowsMost = 34;

const channel = (color, i) => parseInt(color.slice(1 + 2 * i, 3 + 2 * i), 16);
export const blend = (from, to, share) => "#" + [0, 1, 2].map(i =>
  Math.round(channel(from, i) + (channel(to, i) - channel(from, i)) * share).toString(16).padStart(2, "0")).join("");
const round = n => Math.round(n * 100) / 100;

function division(total) {
  const base = 10 ** Math.floor(Math.log10(total / 10));
  return base * [1, 2, 5, 10].find(n => total / (n * base) <= 10);
}

export function adjust({ start, dx, shift, data: { key, units } }) {
  if (!dx) return {};
  const step = shift ? 0.1 : 1;
  const delta = Math.round(dx * units / step) * step;
  const value = Number((start[key] + delta).toPrecision(12));
  return { [key]: key === "duration" ? Math.max(0, value) : value };
}

export function runSheet({ delays, factors, length, total, fault, elapsed, progress, ports }) {
  const { face, ink, formatNumber } = instruments, { linear } = gp;
  const count = delays?.length ?? 0, rows = Math.min(count, rowsMost);
  const at = Array.from({ length: rows }, (_, i) => rows === count ? i : Math.round(i * (count - 1) / (rows - 1)));
  const pitch = rows ? Math.min(25, (bottom - top) / rows) : 0, y0 = (top + bottom) / 2 - pitch * rows / 2;
  const bar = pitch * 0.72;
  const step = total > 0 ? division(total) || total : 10;
  const span = Math.max(step, Math.ceil((total || 0) / step) * step);
  const unit = span / (right - left) || 1;
  const x = time => left + time / unit;
  const bars = at.map((index, i) => ({
    start: x(delays[index]), end: x(delays[index] + length),
    y: y0 + pitch * (i + 0.5), value: progress?.[index], factor: factors[index],
  }));
  const sheet = face(width, height, p => {
    const { draw, text, path, line } = p;
    p.opening(0, 0, width, height);
    draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: linear("#f7f3e4", "#ebe6d2") });
    for (let i = 0; i <= 10 && i * step <= span; i++) {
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
        if (factor && !ports.offset.connected && w > 18) draw.circle(start + 6, y, 2, { fill: "#254d45" });
        if (!ports.duration.connected) {
          const edge = Math.max(start + 1, end - 3);
          line(edge, y - bar / 3, edge, y + bar / 3, "#284840", 2);
          if (w > 11) line(edge - 3, y - bar / 3, edge - 3, y + bar / 3, "#284840", 1);
        }
      }
    }
    if (fault || !count) text(width / 2, (top + bottom) / 2 + 4, fault ?? (delays ? "No elements" : "—"), "#77796f", 12);
    if (total != null) {
      const { text: value, unit } = formatNumber("duration", total);
      text(left, scale + 2, "0", ink, 12, "start");
      text(right, scale + 2, "Total   " + value + " " + unit, ink, 12, "end", 175);
    }
    if (elapsed != null && count) {
      const cursor = round(Math.max(left, Math.min(right, x(elapsed))));
      line(cursor, 12, cursor, bottom + 7, "#c9371c", 1.8);
      path(`M${cursor - 4} ${bottom + 9}l4 -6 4 6Z`, "#c9371c", 1, "#c9371c");
      if (ports.elapsed.connected) return p.lip(0, 0, width, height, { ends: 7 });
      draw.rect(cursor - 10, 3, 20, 13, { radius: 3, fill: linear("#fbfcfb", "#98a4a8"), stroke: "#434c50", shadow: p.cast(1.6) });
      for (const dx of [-4, 0, 4]) line(cursor + dx, 6, cursor + dx, 13, "#4d5a5f", 1.2);
    }
    p.lip(0, 0, width, height, { ends: 7 });
  });
  const root = gp.div().sizeFull().relative().child(sheet.absolute().inset(0));
  if (count && !ports.elapsed.connected) {
    root.child(gp.div().absolute().left(left).top(0).size(right - left, bottom + 10).cursor("ew-resize")
      .onDrag(ui.dragX("elapsed", { min: 0, max: span, step: 1 })));
  }
  for (const { start, end, y, factor } of bars) {
    const grip = (key, begin, end, slope) => {
      if (ports[key].connected || !slope || end <= begin) return;
      const w = end - begin;
      root.child(gp.div().absolute().left(begin).top(y - pitch / 2).size(w, pitch).rounded(2)
        .hover({ bg: "#ffc06b45" }).cursor(key === "duration" ? "ew-resize" : "grab")
        .onDrag(ui.action("adjust", { key, units: w * unit / slope })));
    };
    const cut = Math.max(start + 2, end - 10);
    grip("offset", start - 7, cut, factor);
    grip("duration", cut, end + 8, 1);
  }
  return ui.fixed(width, height, root);
}
runSheet.progress = (top + bottom) / 2 / height;
runSheet.total = (scale - 2) / height;
