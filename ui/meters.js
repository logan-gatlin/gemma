function meters(pathPoint) {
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

  function loom(live, pitch = 34) {
    const { face } = instruments, width = fieldSize.width, height = Math.max(1, live.length) * pitch;
    const jackets = ["#d2584a", "#3f9d68", "#4a86cc", "#9169bd", "#d9a441", "#4fa8ad"];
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
      for (const x of [136, 176]) {
        draw.rect(x, y - half - 1.8, 5.4, 2 * half + 3.6, { radius: 1.6, fill: "#0a0d0e", shadow: p.cast(1) });
        draw.rect(x + 0.6, y - half - 1.2, 4.2, 2 * half + 2.4, { radius: 1.2, fill: linear("#fbfcf9", "#a5afb2") });
      }
      p.lip(0, 0, width, height, { ends: 4 });
    }));
  }

  function copies(values, count, fault) {
    const { plate, mint, low } = instruments;
    const list = Array.isArray(values) ? values : [null];
    const print = (n, digits, bare, letters) => {
      if (Array.isArray(n) && n.length <= 4 && n.every(Number.isFinite)) {
        const items = n.join(",");
        if (items.length <= 7) return "[" + items + "]";
      }
      if (!Number.isFinite(n)) return instruments.short(n, letters);
      const size = Math.abs(n);
      if (size && (size >= 1e5 || size < 1e-3)) return n.toExponential(digits - 1).replace(/\.?0*e\+?/, "e");
      const text = String(Number(n.toPrecision(Math.max(digits, String(Math.floor(size)).length))));
      return bare ? text.replace(/^(-?)0\./, "$1.") : text;
    };
    const measure = text => Array.from(text).reduce((sum, c) => sum + (c === "." || c === "-" ? 0.32 : 0.62), 0);
    const n = Number.isSafeInteger(count) && count > 0 ? count : 1;
    return plate(84, p => {
      const { draw, line, path, text } = p, { linear } = gp;
      const slit = 201, from = 6, room = slit - 9 - from, gap = 2, apart = 6;
      const window = p.input(15), y = p.output(60);
      p.well(0, 0, 212, 2 * window);
      p.opening(slit - 1, 36, 13, 48);
      draw.rect(3, y - 14.5, slit + 1, 33, { fill: "#0b101330" });
      draw.rect(3, y - 17, slit + 2, 33, { fill: linear("#f3dfa6", "#e6cb84") });
      line(3.5, y - 16.5, 3.5, y + 15.5, "#a98d45", 1);

      if (fault) {
        text(106, 20, list.length + (list.length === 1 ? " item" : " items"), mint, 13);
        text(99, y + 4, fault, "#852d1d", 14, "middle", room);
      }
      const groups = Math.max(1, list.length), span = w => n * w + (n - 1) * gap;
      const fitted = (room - (groups - 1) * apart - groups * (n - 1) * gap) / (groups * n);
      const shown = fault ? [] : list.slice(0, 9);
      const numeric = shown.every(value => value == null || Number.isFinite(value));
      const formats = [[3, false, 5], [3, true, 3], [2, true, 2]].map(([digits, bare, letters]) => {
        const names = shown.map(value => print(value, digits, bare, letters));
        const widest = Math.max(1, ...names.map(measure));
        const least = Math.max(17.5, (numeric ? 8 : 9.5) * widest + 2.4);
        const label = Math.max(least, Math.min(fitted, numeric ? 32 : 64));
        return { names, label, size: Math.min(14, (label - 2.4) / widest) };
      });
      const { names, label, size } = formats.find(f => f.label <= fitted) ?? formats.at(-1);
      const used = groups * span(label) + (groups - 1) * apart;
      const more = used > room + 0.01;
      const end = from + room - (more ? 14 : 0);
      let x = from + Math.max(0, (room - used) / 2), brackets = "";
      if (!list.length) text(106, 20, "Empty", low, 13);
      for (let i = 0; i < shown.length && x + label <= end + 0.01; i++) {
        const copies = Math.min(n, Math.floor((end - x + gap + 0.01) / (label + gap)));
        const last = x + copies * (label + gap) - gap;
        text((x + last) / 2, 19, names[i], list[i] == null ? low : mint, Math.min(13, size * 1.15), "middle", last - x);
        if (values == null) break;
        brackets += `M${x + 1} 22v2.5H${last - 1}` + (copies < n ? "" : "v-2.5");
        for (let k = 0; k < copies; k++) {
          const at = x + k * (label + gap);
          draw.rect(at + 0.5, y - 12.6, label, 26, { radius: 3, fill: "#0b101326" });
          draw.rect(at, y - 13.5, label, 26, { radius: 3, fill: "#fbfaf4" });
          text(at + label / 2, y - 0.5 + size * 0.36, names[i], "#23211c", size, "middle", label - 2);
        }
        x = last + apart;
      }
      if (brackets) path(brackets, mint + "90", 1.2);
      if (more && values != null && !fault) {
        text(202, 18, "…", mint, 12, "end");
        text(190, y + 4, "…", "#453924", 12, "end");
      }
      draw.rect(slit - 7, y - 17, 13, 33, { fill: linear("#1a140500", "#1a1405e0", 90) });
      draw.rect(slit + 5, 37, 6, 46, { radius: 2, fill: "#0e1416" });
      const blade = (tip, root, back, top) => {
        let d = `M${back} ${top}H${root}`;
        for (let at = 36; at < 84; at += 4) d += `L${tip} ${at + 2}L${root} ${Math.min(at + 4, 120 - top)}`;
        return d + `H${back}Z`;
      };
      draw.rect(slit - 11, y - 17, 5, 33, { fill: linear("#1a140500", "#1a140560", 90) });
      draw.path(blade(slit - 7.6, slit - 4.6, slit + 3.4, 36), { fill: "#39454a" });
      draw.path(blade(slit - 6, slit - 3.6, slit + 2.6, 36.9), { fill: "#c3cccd" });
      line(slit - 2.8, 37, slit - 2.8, 83, "#f9fcfb", 1.3);
      for (const at of [40.4, 79.6]) p.screw(slit - 0.2, at, 2.4);
    });
  }

  return { register, counter, clock, loom, copies };
}
