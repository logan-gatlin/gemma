function scopes(pathPoint) {
  function recorder(sample, { labels, color, phase, value, linkage }) {
    const { face, ink, tint } = instruments;
    const height = 106, middle = 45, amplitude = 29, left = 78, limit = 1.6;
    const pen = (212 + left) / 2, turn = 0.8 * (212 - left), reach = pen - left;
    const valid = Number.isFinite(phase), now = valid ? phase : 0.5;
    const x = t => Math.round(100 * (pen + (t - now) * turn)) / 100;
    const from = now - reach / turn, to = now + reach / turn, divisions = labels.length;
    const cx = 35, rim = 34, unit = amplitude / limit;
    const point = (t, r) => {
      const a = 2 * Math.PI * (t + (linkage.ahead ? 0.25 : 0));
      return [cx + r * Math.cos(a), middle - r * Math.sin(a)];
    };

    const base = face(212, height, p => {
      p.opening(left, 0, 212 - left, height);
      p.disc(cx, middle, rim, "steel");
      p.draw.circle(cx, middle, rim - 3, { fill: gp.linear("#f4f7f5", "#cbd3d4") });
      p.draw.circle(cx, middle, unit, { stroke: "#5d6a6e70", strokeWidth: 1 });
      let marks = "";
      for (let i = 1; i < 24; i++) marks += "M" + pathPoint(...point(i / 24, i % 6 ? 27.5 : 24.5)) + "L" + pathPoint(...point(i / 24, 30));
      p.path(marks, "#5d6a6e", 1);
      p.draw.path("M" + [[0, 21], [0.024, 30], [-0.024, 30]].map(([t, r]) => pathPoint(...point(t, r))).join("L") + "Z", { fill: ink });
    });

    const paper = face(212, height, ({ path, text, tape }) => {
      const mod = (i, n) => (i % n + n) % n;
      tape(left, 4, 212 - left, height - 8, { pitch: turn / 9, origin: x(0) });
      let grid = "", ticks = "", poles = "";
      for (let i = Math.ceil(from * 16); i <= to * 16; i++) grid += `M${x(i / 16)} ${middle - amplitude - 3}V${middle + amplitude + 3}`;
      for (let i = -3; i <= 3; i++) grid += `M${left} ${middle + i * unit / 2}H212`;
      path(grid, "#5f97a83d", 0.8);
      for (let i = Math.floor(from * divisions); i <= Math.ceil(to * divisions); i++) {
        const t = mod(i, divisions) / divisions;
        if (!sample || Number.isFinite(sample(t))) ticks += `M${x(i / divisions)} ${middle - 2.5}v5`;
        else for (let top = middle - amplitude - 2; top < middle + amplitude + 1; top += 6) poles += `M${x(i / divisions)} ${top}v2.6`;
        const name = labels[mod(i, divisions)], at = x(i / divisions), room = Math.min(at - left, 212 - at) - 3 * name.length;
        const print = Math.round(255 * Math.max(0, Math.min(1, 1 + room / 6)));
        if (print) text(at, 91, name, ink + print.toString(16).padStart(2, "0"), 10.5, "middle", 32, false);
      }
      path(`M${left} ${middle}H212` + ticks, "#5c6f76", 1.1);
      if (poles) path(poles, "#8a7f6b", 1);
      const steps = 96, first = Math.floor(from * steps), last = Math.ceil(to * steps);
      const inside = n => Number.isFinite(n) && Math.abs(n) <= limit;
      const edge = (within, beyond) => {
        for (let i = 0; i < 16; i++) {
          const mid = (within + beyond) / 2;
          if (inside(sample(mid))) within = mid;
          else beyond = mid;
        }
        return within;
      };
      const dot = t => pathPoint(x(t), middle - amplitude * sample(t) / limit);
      let d = "", drawing = false;
      for (let i = first; sample && i <= last; i++) {
        const t = i / steps, on = inside(sample(t));
        if (on && !drawing) d += "M" + (i > first ? dot(edge(t, t - 1 / steps)) + "L" : "") + dot(t);
        else if (on) d += "L" + dot(t);
        else if (drawing) d += "L" + dot(edge(t - 1 / steps, t));
        drawing = on;
      }
      if (d) path(d, tint(color, -0.4), 2.4);
    });

    const works = face(212, height, p => {
      const { draw, line } = p, { linear } = gp;
      p.lip(left, 0, 212 - left, height, { ends: 7 });
      const stop = amplitude + 4, down = valid && Number.isFinite(value);
      const reading = down ? value : valid || !sample ? null : sample(now);
      const level = Number.isFinite(reading) ? Math.max(-stop, Math.min(stop, reading * unit)) : stop;
      const y = middle - level, corner = point(now, unit);
      const [ux, uy] = [(corner[0] - cx) / unit, (corner[1] - middle) / unit];
      p.rod(corner[0] - 26 * uy, corner[1] + 26 * ux, corner[0] + 26 * uy, corner[1] - 26 * ux, 4, "brass");
      p.rod(...point(now, -33), ...point(now, 33), 4, "brass");
      p.disc(cx, middle, 4, "steel", { shadow: false });
      const parked = linkage.gate === undefined, gate = parked ? 4.5 : cx + linkage.gate * unit;
      const guide = cx + rim + 3.4, ends = [middle - stop - 7, middle + stop + 7];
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
      p.disc(parked ? corner[0] : gate, y - 0.5, 3.4, "brass", { shadow: false });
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
    });

    const strip = gp.div().absolute().left(-left - 1).top(-1).size(212, height).child(paper);
    const slot = ui.fixed(212, height, gp.div().sizeFull().relative().child(base)
      .child(gp.div().absolute().left(left + 1).top(1).size(210 - left, height - 2).overflowHidden().child(strip))
      .child(gp.div().absolute().inset(0).child(works)));
    slot.guides = { input: middle / height, output: middle / height };
    return slot;
  }

  function changeScope(history, input, output, edge) {
    const { screen, mint, amber, low } = instruments;
    const { now, span, points } = history ?? { now: 0, span: 4, points: [[0, input, output]] };
    const left = edge === "change" ? 14 : 34, right = 198, start = now - span;
    const x = time => Math.max(left, Math.min(right, left + (time - start) / span * (right - left)));
    let first = 0;
    while (first + 1 < points.length && points[first + 1][0] <= start) first++;
    const visible = points.slice(first);
    let min = 0, max = 1;
    for (const [, value] of visible) {
      if (Number.isFinite(value)) {
        min = Math.min(min, value);
        max = Math.max(max, value);
      }
    }
    return screen(116, p => {
      p.graticule(left, 13, right, 89, 8, 4);
      function channel(index, center, color) {
        const y = value => {
          if (typeof value === "boolean") return center + (value ? -12 : 12);
          if (!Number.isFinite(value)) return center;
          const scale = Math.max(Math.abs(min), max);
          const level = (value / scale - min / scale) / (max / scale - min / scale);
          return Math.round((center + 12 - level * 24) * 100) / 100;
        };
        let level = y(visible[0][index]);
        let path = 'M' + left + ' ' + level;
        for (let i = 1; i < visible.length; i++) {
          const row = visible[i], next = y(row[index]);
          if (level !== next) path += 'H' + x(row[0]).toFixed(2) + 'V' + next;
          else if (index === 1 && row[1] == null && row[2])
            path += 'H' + x(row[0]).toFixed(2) + 'v-10v10';
          level = next;
        }
        p.trace(path + 'H' + right, color, 2.1);
        p.draw.circle(right, level, 3, { fill: color });
      }
      channel(1, p.input(30), mint);
      channel(2, p.output(72), "#ffda50");
      const rise = edge === "rise";
      if (rise || edge === "fall") {
        const sign = rise ? 1 : -1;
        const starts = visible.flatMap((row, i) => i && visible[i - 1][1] === !rise && row[1] === rise ? [x(row[0])] : []);
        let marks = "";
        starts.forEach((at, i) => {
          const room = Math.min(at - (starts[i - 1] ?? -Infinity), (starts[i + 1] ?? Infinity) - at);
          const r = Math.min(5, Math.round(45 * room) / 100);
          if (r > 1) marks += `M${pathPoint(at - r, 30 + 0.9 * r * sign)}h${2 * r}l${-r} ${-1.8 * r * sign}Z`;
        });
        if (marks) p.draw.path(marks, { fill: amber });
        p.path(rise ? "M9 53h7v-11h7M12.5 48.5l3.5-3.5 3.5 3.5" : "M9 42h7v11h7M12.5 46.5l3.5 3.5 3.5-3.5", amber, 1.7);
      }
      p.text(left, 106, "−" + span + "s", low, 11, "start", 38, false);
      p.text((left + right) / 2, 106, "−" + span / 2 + "s", low, 11, "middle", 38, false);
      p.text(right, 106, "Now", low, 11, "end", 38, false);
    });
  }

  const chamber = [[-26, -37], [26, -37], [26, -26], [23, -20], [2, -2], [-2, -2], [-23, -20], [-26, -26]];
  const grainRadius = 1.65, pitch = 4.5;
  const seats = [];
  for (let row = 0; row <= 8; row++) {
    const y = 35.3 - row * 3.9;
    for (let col = -6; col <= 6; col++) {
      const x = (col + (row % 2) / 2) * pitch;
      if (chamber.every(([a, b], i) => {
        const [u, v] = chamber[(i + 1) % chamber.length];
        return (u - a) * (-y - b) - (v - b) * (x - a) >= grainRadius * Math.hypot(u - a, v - b);
      })) seats.push([x, y]);
    }
  }
  const grainCount = Math.round(seats.length * 0.72);
  const lowest = slope => ([x, y], [u, v]) => v - y + slope * (Math.abs(x) - Math.abs(u)) || x - u;
  const mound = seats.toSorted(lowest(0.42)).slice(0, grainCount);
  const hopper = seats.map(([x, y]) => [-x, -y]).sort(lowest(0)).slice(0, grainCount);
  const landing = [mound[0][1]];
  for (const [, y] of mound) landing.push(Math.min(landing.at(-1), y - pitch));

  function hourglass(context) {
    const period = 1.2, flip = 0.3;
    const cycle = context.delayCycle(period);
    const phase = cycle ? (Math.round(cycle.elapsed * 1e6) % (period * 1e6)) / 1e6 : 0;
    const turn = phase < flip ? phase / flip : 0;
    const angle = Math.PI * turn * turn * (3 - 2 * turn);
    const c = Math.cos(angle), s = Math.sin(angle);
    const rotate = ([x, y]) => [x * c - y * s, x * s + y * c];
    const sideLength = 124, center = sideLength / 2;
    const point = ([x, y]) => pathPoint(center + x, center + y);
    const path = points => "M" + points.map(point).join("L");
    return instruments.screen(sideLength, p => {
      const { draw } = p;
      const brightness = cycle ? Math.min(1, cycle.elapsed / 0.12, cycle.remaining / 0.16) : 0;
      const light = (base, high) => "#" + base.map((n, i) =>
        Math.round(n + (high[i] - n) * brightness).toString(16).padStart(2, "0")).join("");
      const glass = light([114, 153, 151], [136, 246, 219]);
      const sand = light([187, 148, 96], [255, 182, 83]);
      for (const side of [1, -1]) {
        const project = ([x, y]) => rotate([side * x, side * y]);
        const bowl = chamber.map(project);
        draw.path(path(bowl) + "Z", { fill: "#102326" });
        const rim = [[-32,-43],[32,-43]].map(project);
        p.path(path(rim), glass, 5);
        const wall = [[-29,-39],[-29,-25],[-25,-18],[-4,0],[4,0],[25,-18],[29,-25],[29,-39]];
        for (const edge of [wall.slice(0,4), wall.slice(4)])
          p.path(path(edge.map(project)), glass, 2.6);
      }
      const grain = ([x, y]) => draw.circle(center + x, center + y, grainRadius, { fill: sand });
      if (phase < flip) {
        const slope = 0.42 * Math.max(0, 1 - 3 * turn);
        seats.map(rotate).sort(lowest(slope)).slice(0, grainCount).forEach(grain);
      } else {
        const beats = grainCount - 1 + landing[grainCount - 1] / pitch;
        const progress = beats * (phase - flip) / (period - flip);
        let settled = 0;
        for (let i = 0; i < grainCount; i++) {
          const y = (progress - i) * pitch;
          if (y < 0) grain(hopper[grainCount - 1 - i]);
          else if (y < landing[settled]) grain([0, y]);
          else grain(mound[settled++]);
        }
      }
    }, sideLength);
  }

  const alarmBars = [
    [0,0,16,0], [16,0,16,16], [16,16,16,32], [0,32,16,32],
    [0,16,0,32], [0,0,0,16], [0,16,16,16],
    [8,2,8,14], [8,18,8,30], [2.4,2,7.4,14], [13.6,2,8.6,14],
  ].map(([x,y,endX,endY], index) => {
    const dx = endX - x, dy = endY - y, length = Math.hypot(dx, dy);
    const r = index < 7 ? 1.8 : 1.35;
    const ends = [[0.6,0],[r+0.6,-r],[length-r-0.6,-r],[length-0.6,0],[length-r-0.6,r],[r+0.6,r]];
    return ends.map(([u,v]) => {
      const a = x + (u * dx - v * dy) / length, b = y + (u * dy + v * dx) / length;
      return [a + (32 - b) * 0.07, b - 32];
    });
  });
  const alarmGlyphs = {
    0:0x3f, 1:0x06, 2:0x5b, 3:0x4f, 4:0x66, 5:0x6d, 6:0x7d, 7:0x07, 8:0x7f, 9:0x6f,
    s:0x6d, m:0x636, i:0x189, n:0x54, h:0x74, d:0x5e, e:0x79, "-":0x40, "+":0x1c0,
  };
  function alarmDigits(p, token, color, center, entry) {
    const clock = token.includes(":");
    const editing = entry?.window(20, false);
    const glyphs = editing?.glyphs ?? Array.from(token.slice(-20), ch => ({ ch }));
    const negative = clock && /^-\d/.test(token) && glyphs[0]?.ch === "-";
    if (negative) {
      p.line(8, center, 13, center, color, 2.5);
      glyphs.shift();
    }
    const cells = [];
    let width = 0, fraction = false, previousDigit = false;
    for (const glyph of glyphs) {
      const ch = glyph.ch.toLowerCase();
      const unit = /[sminhd]/.test(ch);
      if (unit && previousDigit) width += 6;
      const scale = unit ? 0.7 : fraction ? 0.6 : 1;
      const pitch = ch === ":" ? 11 : ch === "." || ch === " " ? 8 : Math.ceil(24 * scale);
      cells.push({ ch, x: width, scale, index: glyph.index });
      width += pitch;
      previousDigit = /[0-9]/.test(ch);
      if (clock && ch === ".") fraction = true;
    }
    const fit = Math.min(1, 220 / Math.max(1, width));
    const baseline = center + 16;
    const paths = ["", "", ""];
    for (const { ch, x, scale } of cells) {
      const left = 18 + fit * x;
      if (ch === " ") continue;
      if (ch === ":") {
        for (const y of [center - 8, center + 8]) p.draw.circle(left + 3 * fit, y, 2.2, { fill: color });
      } else if (ch === ".") {
        p.draw.circle(left, baseline, 2, { fill: color });
      } else {
        const mask = alarmGlyphs[ch] ?? 0x53;
        alarmBars.forEach((bar, bit) => {
          const run = bar.map(([u,v]) => pathPoint(left + fit * scale * u, baseline + scale * v));
          const layer = mask & (1 << bit) ? 2 : bit < 7 ? 1 : 0;
          paths[layer] += "M" + run.join("L") + "Z";
        });
      }
    }
    const inks = ["#203032", "#283b3c", color];
    paths.forEach((d, i) => { if (d) p.draw.path(d, { fill: inks[i] }); });
    if (entry) {
      const stops = cells.map(({ index, x }) => [index, 18 + fit * x]);
      if (negative) stops.unshift([0, 8]);
      stops.push([editing.end, 18 + fit * width]);
      const [from, to] = entry.mark(stops);
      const left = from === to ? Math.min(228, from) : from;
      const right = from === to ? left + 10 : Math.max(left + 2, to - 4);
      p.line(left, baseline + 6, right, baseline + 6, color, 2);
    }
  }

  function alarm(context) {
    const { mint, low, dim, numberFace } = instruments;
    const active = context.output("value"), status = 20;
    const clock = { width: 248, height: 90, header: 30, format: "clock", inlineEntry: true };
    const setting = numberFace(context, "time", clock, (p, { value, text, unit, color, center, entry }) => {
      p.well(0, 0, p.width, p.height);
      const remaining = context.output("remaining");
      const reading = value == null ? "--:--:--.---" : text + unit;
      if (remaining != null && !entry) {
        p.text(16, 25, "TIME LEFT", color, 13, "start");
        p.text(92, 25, "of " + reading, low, 13, "start", 114);
      } else {
        p.text(16, 25, "ALARM", low, 13, "start");
        p.line(73, status, 198, status, "#395152");
      }
      const bell = active ? mint : active == null ? dim : low;
      const dome = "M214 25Q217 22 217 17A6 6 0 0 1 229 17Q229 22 232 25Z";
      p.path(dome, bell, 1.7, active ? bell : undefined);
      p.line(223, 10, 223, 11, bell, 2.6);
      p.line(222, 28, 224, 28, bell, 2.4);
      if (active) {
        p.path("M213 13Q208 17 212 22M209 10Q201 17 207 25M233 13Q238 17 234 22M237 10Q245 17 239 25", mint, 2);
      }
      const countdown = remaining == null ? null : formatNumber("clock", remaining);
      const digits = countdown ? countdown.text + countdown.unit : reading;
      alarmDigits(p, entry?.text ?? digits, color, center, entry);
    });
    return ui.ports(ui.ports(setting, { input: "time", output: "remaining" }), { output: "value", at: status / clock.height });
  }

  function pendulum(level, rate, phase) {
    const { face, ink } = instruments;
    const width = 212, height = 178, x = width / 2, pivot = 18, reach = 0.6;
    return ui.fixed(width, height, face(width, height, p => {
      const { draw, line, path } = p, { linear } = gp;
      const at = (angle, radius, across = 0) => [
        x - radius * Math.sin(angle) + across * Math.cos(angle),
        pivot + radius * Math.cos(angle) + across * Math.sin(angle),
      ];
      const angle = value => reach * (1 - 2 * value);
      const scale = 114;
      p.opening(0, 0, width, height);
      draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: linear("#e9e4cf", "#f7f3e4") });
      let marks = "";
      for (let i = 0; i <= 20; i++) {
        const a = angle(i / 20);
        marks += `M${pathPoint(...at(a, scale - (i % 5 ? 5 : 10)))}L${pathPoint(...at(a, scale))}`;
      }
      path(marks, "#59584f", 1.4);
      let trail = "";
      for (let i = 0; i <= 40; i++) {
        const value = (1 - Math.cos(2 * Math.PI * (phase - i / 28))) / 2;
        trail += (i ? "L" : "M") + pathPoint(at(angle(value), scale)[0], pivot + scale + 6 + i * 0.95);
      }
      if (Number.isFinite(phase)) path(trail, "#c62d18", 1.6);
      for (const value of [0, 1]) {
        const [tx, ty] = at(angle(value) * 1.24, scale - 5);
        p.text(tx, ty + 6, String(value), ink, 18);
      }
      p.lip(0, 0, width, height);

      draw.rect(x - 32, 2, 64, 24, { radius: 4, fill: "#39454a", shadow: p.cast(2) });
      draw.rect(x - 31, 3, 62, 22, { radius: 3, fill: linear("#fcfdf8", "#929fa3") });
      for (const side of [-1, 1]) p.screw(x + side * 23, 14, 4);
      p.disc(x, pivot, 13, "steel");
      draw.circle(x, pivot, 10.5, { fill: "#232a2d" });

      const a = Number.isFinite(level) ? angle(Math.max(0, Math.min(1, level))) : 0;
      const speed = Number.isFinite(rate) ? Math.min(1, Math.abs(rate) / 2) : 0;
      const arm = (radius, across) => at(a, radius, across);
      const distance = 76 - 36 * speed, [bx, by] = arm(distance);
      const tip = scale - 10;
      const neck = tip - 13;
      const pointer = drop => {
        const point = (r, side) => {
          const [px, py] = arm(r, side);
          return pathPoint(px, py + drop);
        };
        return `M${point(neck, -3)}L${point(neck, 3)}L${point(tip, 0)}Z`;
      };
      const [sx, sy] = arm(neck - 2);
      line(x, pivot + 4, sx, sy + 4, "#0b10132c", 6);
      draw.path(pointer(4), { fill: "#0b10132c" });
      draw.circle(bx, by + 4, 17, { fill: "#0b10132c" });
      for (const [offset, thickness, color] of [[0, 6, "#39454a"], [0, 5, "#aab4b7"], [-1.3, 1.6, "#f6faf7"]])
        line(...arm(0, offset), ...arm(neck - 2, offset), color, thickness);
      draw.path(pointer(0), { fill: "#c62d18" });
      p.disc(x, pivot, 8, "brass");
      p.screw(x, pivot, 4.5);

      p.disc(bx, by, 17, "brass", { shadow: false });
      draw.circle(bx, by, 14, { fill: linear("#f9d993", "#c38a40"), stroke: "#935f29", strokeWidth: 0.9 });
      draw.circle(bx, by, 10.5, { stroke: "#97662c", strokeWidth: 0.8 });
      draw.circle(bx, by, 9.6, { stroke: "#fce3a2", strokeWidth: 0.8 });
      p.disc(bx, by, 5.5, "steel", { shadow: false });
      line(...arm(distance, -3.5), ...arm(distance, 3.5), "#374348", 1.6);
    }));
  }

  return { recorder, changeScope, hourglass, alarm, pendulum };
}
