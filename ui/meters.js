function meters(pathPoint) {
  const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];
  function register(p, x, y, width, height, value, color, positions = 6) {
    p.well(x, y, width, height);
    p.number(value, { x: x + 7, y: y + height / 2, width: width - 14, size: height * 0.6, color, digits: positions });
  }

  function counter(value, { width = 166 } = {}) {
    return instruments.readout(value, { width, height: 68, inset: 12,
      size: 38, format: "integer", color: instruments.ivory });
  }

  function elapsed(p, seconds, y, room) {
    const { mint, low } = instruments;
    const whole = Math.floor(seconds);
    const parts = [];
    const add = (value, unit) => parts.push({
      digits: String(value).padStart(2, "0"), unit, width: unit === "m" ? 17 : 12,
    });
    if (whole >= 86400) add(Math.floor(whole / 86400), "d");
    if (whole >= 3600) add(Math.floor(whole / 3600) % 24, "h");
    if (whole >= 60) add(Math.floor(whole / 60) % 60, "m");
    add(whole % 60, "s");

    const gap = parts.length === 4 ? 8 : 12;
    const cells = parts.reduce((n, part) => n + part.digits.length, 0);
    const spacing = parts.reduce((n, part) => n + part.width, (parts.length - 1) * gap);
    const pitch = Math.min(28 * 0.59, (room - 24 - spacing) / cells);
    const size = pitch / 0.59;
    const baseline = y + size * 0.35;
    let x = (room - spacing - cells * pitch) / 2;
    for (const { digits, unit, width } of parts) {
      x += digits.length * pitch;
      p.text(x, baseline, digits, mint, size, "end");
      p.text(x + 3, baseline, unit, low, 14, "start");
      x += width + gap;
    }
  }

  function clock(seconds) {
    const { plate, ink } = instruments;
    const r = 96, y = r + 3, windowTop = y + r + 11, height = 48;
    return plate(windowTop + height, p => {
      const x = p.width / 2;
      const { draw, path } = p, { linear } = gp;
      draw.circle(x, y, r, { fill: "#39454a", shadow: p.cast(1.6) });
      draw.circle(x, y, r - 0.8, { fill: linear("#fdfefb", "#7c888c") });
      draw.circle(x, y, r - 4.6, { fill: linear("#5a666a", "#eef2f0") });
      draw.circle(x, y, r - 5.6, { fill: linear("#8f8a75", "#f7f3e4") });
      draw.circle(x, y + 1, r - 6.6, { fill: linear("#ebe6d2", "#f9f6ea") });
      const at = (turn, radius, across = 0, drop = 0) => {
        const a = turn * 2 * Math.PI, sin = Math.sin(a), cos = Math.cos(a);
        return pathPoint(x + radius * sin + across * cos, y - radius * cos + across * sin + drop);
      };
      const rim = r - 12, running = Number.isFinite(seconds);
      let fine = "", bold = "";
      for (let i = 0; i < 60; i++) {
        const mark = length => `M${at(i / 60, rim - length)}L${at(i / 60, rim)}`;
        if (i % 5) fine += mark(5);
        else bold += mark(10);
      }
      path(fine, "#827f70", 1.2);
      path(bold, ink, 2.8);
      const print = (radius, size, count, color) => {
        for (let i = 1; i <= 12; i++) {
          const angle = i * Math.PI / 6;
          p.text(x + Math.sin(angle) * radius, y - Math.cos(angle) * radius + size * 0.35, String(i * count), color, size);
        }
      };
      print(63, 13, 5, ink);
      const minutes = instruments.travel("minutes", running && seconds >= 60 ? 1 : 0);
      const hours = instruments.travel("hours", running && seconds >= 3600 ? 1 : 0);
      if (hours > 0) print(38, 10, 1, "#827f70" + Math.round(255 * hours).toString(16).padStart(2, "0"));
      const hand = (period, tip, tail, root, end, color, lift) => {
        const turn = seconds % period / period;
        const blade = drop => "M" + [[-tail, -root], [tip, -end], [tip, end], [-tail, root]]
          .map(([radius, across]) => at(turn, radius, across, drop)).join("L") + "Z";
        draw.path(blade(lift), { fill: "#0b101338" });
        draw.path(blade(0), { fill: color });
      };
      if (hours > 0) hand(43200, 28 * hours, 3, 4, 2.8, ink, 1.4);
      if (minutes > 0) hand(3600, (rim - 26) * minutes, 3, 3, 1.6, ink, 1.9);
      if (running) hand(60, rim - 2, 17, 1.6, 0.8, "#d3260f", 2.4);
      p.disc(x, y, 6, "brass");
      const middle = p.output(windowTop + height / 2);
      p.well(0, windowTop, p.width, height);
      elapsed(p, seconds, middle, p.width);
    });
  }

  function loom(live, bound, pitch = 34) {
    const { face } = instruments, width = fieldSize.width, height = Math.max(1, live.length) * pitch;
    return ui.fixed(width, height, face(width, height, p => {
      const { draw, path } = p, { linear } = gp, y = height / 2, n = live.length;
      p.opening(0, 0, width, height, { fill: "#2a3439" });
      if (!n) {
        for (const [left, right] of [[3.5, width / 2 - 20], [width / 2 + 20, width - 3.5]]) {
          p.line(left, y + 1, right, y + 1, "#435055", 5);
          p.line(left, y, right, y, "#131c20", 5);
        }
        p.trace(`M${width / 2 - 5} ${y - 8}h-5v16h5m10 0h5v-16h-5`, instruments.mint, 2);
        p.lip(0, 0, width, height, { ends: 4 });
        return;
      }
      const step = Math.min(4.6, 26 / n), thick = Math.min(4.4, step + 1), half = (n - 1) * step / 2 + thick / 2;
      let shade = "", light = "";
      const runs = live.map((_, i) => {
        const from = (i + 0.5) * pitch, to = y + (i - (n - 1) / 2) * step;
        const run = drop => `M0 ${from + drop}H14C78 ${from + drop} 62 ${to + drop} 126 ${to + drop}H${width}`;
        shade += run(1.6);
        light += run(-0.25 * thick);
        return run(0);
      });
      path(shade, "#000000b0", thick + 1);
      runs.forEach((run, i) => path(run, live[i] ? jackets[i % jackets.length] : "#59656a", thick));
      path(light, "#ffffff48", 0.25 * thick);
      const sleeve = instruments.travel("sleeve", bound ? 118 : width + 8);
      for (const x of [136, 176]) {
        if (x > sleeve) continue;
        draw.rect(x, y - half - 1.8, 5.4, 2 * half + 3.6, { radius: 1.6, fill: "#0a0d0e", shadow: p.cast(1) });
        draw.rect(x + 0.6, y - half - 1.2, 4.2, 2 * half + 2.4, { radius: 1.2, fill: linear("#fbfcf9", "#a5afb2") });
      }
      if (sleeve < width) {
        p.rod(sleeve + half + 5, y, width + 4, y, 2 * half + 7);
        draw.rect(sleeve, y - half - 6, 9, 2 * half + 12, { radius: 2.5, fill: "#0a0d0e", shadow: p.cast(1.4) });
        draw.rect(sleeve + 0.8, y - half - 5.2, 7.4, 2 * half + 10.4, { radius: 2, fill: linear("#fbfcf9", "#a5afb2") });
      }
      p.lip(0, 0, width, height, { ends: 4 });
    }));
  }

  return { jackets, register, counter, clock, loom };
}
