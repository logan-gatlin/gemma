import { gp, instruments, ui } from "@gemma/core";
import { scaleOf } from "./follow.js";

const glass = 218, side = 255, grip = 26;
export const width = 292, height = 150;
const left = 14, right = glass - 14, top = 16, bottom = 104, foot = height - 8, wide = right - left, middle = (top + bottom) / 2;

function curves({ columns, count, every }, end) {
  const levels = columns.flat(2), [low, high] = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const at = i => left + (end - left) * Math.min(1, i * every / Math.max(1, count - 1)), y = n => bottom - 4 - (n - low) / (high - low) * (bottom - top - 8);
  const most = Math.max(0, ...columns.map(lanes => lanes.length));
  return Array.from({ length: most }, (_, lane) => {
    let path = "", held = false;
    columns.forEach((lanes, i) => {
      const range = lanes[lane];
      if (range) for (const n of range[0] === range[1] ? [range[0]] : range) {
        path += `${held ? "L" : "M"}${gp.round(at(i))} ${gp.round(y(n))}`;
        held = true;
      }
      else held = false;
    });
    return path;
  });
}

function eject(on) {
  const w = 44, h = 30, { linear } = gp, { ink } = instruments;
  const key = instruments.face(w, h, ({ draw }) => {
    draw.rect(0, 0, w, h, { radius: 6, fill: linear("#727b7e", "#ffffff") });
    draw.rect(1, 1, w - 2, h - 2, { radius: 5, fill: "#24292c" });
    draw.rect(3, 2, w - 6, h - 5, { radius: 4, fill: "#828481" });
    draw.rect(3, 2, w - 6, h - 8, { radius: 4, fill: linear("#fffef8", "#deded7"), stroke: "#ffffff", strokeWidth: 0.8 });
    const color = on ? ink : "#a9aaa4";
    draw.path(`M${w / 2 - 7} 14L${w / 2} 6.5L${w / 2 + 7} 14Z`, { fill: color });
    draw.rect(w / 2 - 7, 16.5, 14, 2.6, { fill: color });
  });
  const spot = gp.div().absolute().left(side - w / 2).top(height - h - 8).size(w, h).child(key);
  return on ? spot.cursor("pointer").onPress(ui.set("file", "")) : spot;
}

export function deck({ report, error, file, ejects, live, down }) {
  const { mint, red, amber, ivory, low, dim } = instruments, { recording = null, strip = null, cut = null, at = null, seconds, of, full = null } = report ?? {};
  const on = recording !== null, x = time => left + wide * Math.max(0, Math.min(1, time / seconds));
  const taken = !error && !on && !!file && strip && cut;
  const panel = instruments.face(width, height, p => {
    p.well(0, 0, glass, height);
    if (error) instruments.complain(p, error, glass, height);
    else {
      p.graticule(left, top, right, bottom, 8, 4);
      if (strip) curves(strip, right).forEach((path, i) => p.path(path, i ? mint + "70" : mint, i ? 1.4 : 2.2));
      else if (live && !file) {
        p.trace(`M${left} ${middle}H${right - 6}`, mint, 2.2);
        p.head([right - 8, middle], 0, mint);
      } else p.line(glass / 2 - 7, middle, glass / 2 + 7, middle, dim, 2.4);
      if (on) {
        p.line(right, top - 4, right, bottom + 4, red, 1.6);
        p.lamp(left + 5, foot - 5, true, 5, red);
        p.text(left + 16, foot, instruments.clock(recording), ivory, 13, "start");
        p.text(right, foot, "up to 10 min", low, 11, "end");
      } else if (taken) {
        const [a, b] = [x(cut.start), x(cut.end)];
        for (const [from, to] of [[left, a], [b, right]]) if (to - from > 0.5) p.draw.rect(from, top - 4, to - from, bottom - top + 8, { fill: "#0d1518b0" });
        p.path(`M${a} ${bottom + 4}V${top - 5}H${b}V${bottom + 4}`, amber, 1.6);
        for (const pin of [a, b]) {
          p.draw.circle(pin, bottom + 4, 6.5, { fill: "#0b1013" });
          p.draw.circle(pin, bottom + 4, 5, { fill: amber });
        }
        if (at !== null) p.line(x(cut.start + at), top - 4, x(cut.start + at), bottom + 4, ivory, 1.6);
        instruments.reelFoot(p, { width: glass - 4, base: foot, seconds: cut.end - cut.start, at });
        if (full) p.text(left, foot, "Full: " + full, amber, 11, "start");
      } else if (live) {
        p.lamp(left + 5, foot - 5, true, 5, mint);
        p.text(left + 16, foot, "Live", mint, 13, "start");
      }
    }
    instruments.recordKey(p, side, 48, on, down);
  });
  const parts = [panel, instruments.recordSpot(side, 48).onPress(ui.hold("recordPressed")), eject(ejects)];
  if (taken) for (const key of ["start", "end"])
    parts.push(gp.div().id(key).absolute().left(x(cut[key]) - grip / 2).top(bottom + 4 - grip / 2).size(grip).rounded(grip / 2)
      .hover({ bg: "#ffc06b45" }).cursor("ew-resize").onDrag(ui.action("trim", { key, cut, seconds, of, unit: seconds / wide })));
  return ui.fixed(width, height, gp.div().relative().size(width, height).children(parts));
}
