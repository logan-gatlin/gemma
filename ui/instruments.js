const instruments = (() => {
  const ink = "#292e32", legendInk = "#424b50", alloy = "#d8dbdb", ivory = "#f5f4ec";
  const glass = "#142326", mint = "#78edcb", amber = "#ffb45c";
  const low = "#b1c4c4", dim = "#597074", grid = "#2c4345";
  const axisInk = ["#a53527", "#17623a", "#19538e"];
  const pathPoint = (x, y) => Math.round(x * 1000) / 1000 + " " + Math.round(y * 1000) / 1000;
  const linear = gp.linear;
  const clamp = n => Math.max(0, Math.min(1, n));
  function travel(key, target, ms = 300, state = target) {
    if (!Number.isFinite(target) || !Number.isFinite(ms) || ms < 0)
      throw RangeError("Expected a finite position and nonnegative travel time");
    const frame = currentMotion();
    if (!frame) return target;
    const tracks = frame.tracks ??= new Map();
    const old = tracks.get(key);
    const at = part => {
      if (part.from === part.to) return part.to;
      const t = (frame.now - part.start) / part.ms;
      return t >= 1 ? part.to : part.to + (part.from - part.to) * (1 - t) ** 3;
    };
    let part = old;
    if (!old || old.state !== state) {
      const from = old && ms > 0 ? at(old) : target;
      part = { from, to: target, state, start: frame.now, ms };
      tracks.set(key, part);
    } else {
      part.to = target;
    }
    if (part.from === target || frame.now >= part.start + part.ms) {
      part.from = target;
      part.ms = 0;
      return target;
    }
    frame.moving = true;
    return at(part);
  }

  const tint = (color, fraction) => {
    const target = fraction < 0 ? 0 : 255;
    return "#" + color.slice(1).match(/../g).map(pair => {
      const c = parseInt(pair, 16);
      return Math.round(c + (target - c) * Math.abs(fraction)).toString(16).padStart(2, "0");
    }).join("");
  };
  const tone = value => value == null ? dim : value === false ? low : mint;
  const sample = ({ config, ports }, key) => ports[key]?.connected ? ports[key].value : config[key];

  function short(value, limit = 3) {
    if (value == null) return "—";
    if (typeof value === "boolean") return value ? "True" : "False";
    if (typeof value === "number") return formatNumber("default", value).text;
    if (typeof value === "object") return Array.isArray(value) ? "[" + value.length + "]" : "{…}";
    if (value === "null") return '"null"';
    const chars = Array.from(String(value).slice(0, 2 * (limit + 1)).replace(/[\u0000-\u001f\ufffe\uffff]/gu, "�").toWellFormed());
    return '"' + chars.slice(0, limit).join("") + (chars.length > limit ? "…" : "") + '"';
  }

  function well(draw, x, y, w, h, r = nodeCorners.display) {
    draw.rect(x, y, w, h, { radius: r, fill: linear("#676d6e", "#ffffff") });
    draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: r - 1, fill: linear("#090f10", "#323c3d") });
    draw.rect(x + 3, y + 3, w - 6, h - 6, {
      radius: r - 3, fill: linear("#101c20", "#1b3031"), stroke: "#0c1517",
    });
    draw.rect(x + 4, y + 4, w - 8, Math.min(h * 0.36, 19), {
      radius: Math.max(1, r - 4), fill: linear("#dbf7ff12", "#efffff00"),
    });
  }

  function glow(key, on, color, blur, strength) {
    const alpha = Math.round(travel("glow:" + key, on ? strength : 0, on ? 0 : 260));
    return alpha ? { shadow: { color: color + alpha.toString(16).padStart(2, "0"), blur } } : {};
  }

  function lamp(draw, x, y, value, radius = 6, color = mint) {
    const on = value != null && value !== false;
    draw.circle(x, y, radius + 1.5, { fill: linear("#000000b0", "#ffffff94") });
    draw.circle(x, y, radius + 0.6, { fill: "#12191b" });
    draw.circle(x, y, radius - 0.8, {
      fill: on ? linear(tint(color, 0.57), color) : linear("#1c2729", "#465757"),
      ...glow("lamp", on, color, Math.min(radius * 1.6, 10), 0x8c),
    });
    if (value == null) {
      draw.line(x - radius * 0.42, y, x + radius * 0.42, y, { color: low, width: 1.3, round: true });
    } else {
      draw.circle(x - radius * 0.23, y - radius * 0.35, radius * 0.23, { fill: on ? "#ffffffce" : "#ffffff44" });
    }
  }

  function tools({ draw, width, height }) {
    const text = (x, y, value, color = ivory, size = 14, align = "middle", space, bold = true) => {
      const measure = space && typeof hostLayout !== "undefined" ? { maxWidth: space } : {};
      draw.text(x, y, value, { size, color, align, bold, ...measure });
    };
    const path = (d, stroke, strokeWidth = 2, fill) => draw.path(d, {
      stroke, strokeWidth, round: true, ...(fill ? { fill } : {}),
    });
    const line = (x1, y1, x2, y2, color, width = 1) => draw.line(x1, y1, x2, y2, { color, width, round: true });
    const trace = (d, color, weight = 2) => {
      path(d, color + "25", weight + 3);
      path(d, color, weight);
    };
    const graticule = (x1, y1, x2, y2, cols, rows) => {
      let lines = "";
      for (let i = 0; i <= cols; i++) lines += `M${x1 + (x2 - x1) * i / cols} ${y1}V${y2}`;
      for (let i = 0; i <= rows; i++) lines += `M${x1} ${y1 + (y2 - y1) * i / rows}H${x2}`;
      path(lines, grid, 0.8);
    };
    return {
      draw, width, height, text, path, line, trace, graticule,
      number: (value, options) => paintNumber({ width, height, text, line }, value, options),
      lamp: (...args) => lamp(draw, ...args),
      well: (...args) => well(draw, ...args),
      ...materials({ draw, path, line }),
    };
  }

  function face(width, height, paint) {
    return gp.canvas(args => paint(tools(args)), { width, height }).fontFamily("Noto Sans");
  }
  function portCap() {
    return face(28, 28, ({ draw, cast, line }) => {
      draw.circle(14, 14, 12, { fill: "#1d2326", shadow: cast(1.5) });
      draw.circle(14, 14, 11, { fill: linear("#939b9d", "#333b3f") });
      draw.circle(14, 14, 9.6, { fill: linear("#50595d", "#292f32") });
      draw.circle(14, 14, 8, { fill: linear("#191e20", "#697175") });
      draw.circle(14, 14, 7, { fill: linear("#e5e6df", "#9a9f9d") });
      line(9.8, 14.6, 18.2, 14.6, "#f5f6ed", 2.5);
      line(9.8, 14, 18.2, 14, "#252c30", 2.5);
    }).build(28, 28).canvas;
  }

  function plate(height, paint, width = fieldSize.width) {
    const guides = {};
    const mark = side => y => {
      if (!Number.isFinite(y) || y < 0 || y > height) throw RangeError("Signal must lie on the plate");
      if (side in guides) throw TypeError("Duplicate " + side + " guide");
      guides[side] = y / height;
      return y;
    };
    const panel = face(width, height, p => paint({ ...p, input: mark("input"), output: mark("output") }));
    const slot = ui.fixed(width, height, panel);
    if (Object.keys(guides).length) slot.guides = guides;
    return slot;
  }
  function screen(height, paint, width = fieldSize.width) {
    return plate(height, panel => {
      panel.well(0, 0, width, height);
      paint(panel);
    }, width);
  }

  function operand(input, label, { height = fieldSize.height, idle = false } = {}) {
    const print = plate(height, p => p.text(8, height / 2 + 5, label, idle ? "#8b9599" : legendInk, 14, "middle"), 16);
    return [ui.ports(print, { input })];
  }

  function circuit(rows, diagram, { joined = false } = {}) {
    if (!Array.isArray(rows) || !rows.length || rows.some(row => !Array.isArray(row) || !row.length))
      throw TypeError("A circuit needs nonempty input rows");
    function heightOf(part, input) {
      while (part.type === "ports") {
        if (input && part.at != null && part.at !== 0.5)
          throw RangeError("Circuit inputs must be centered on their rows");
        part = part.widget;
      }
      if (part.type === "svg" || (part.type === "surface" && !part.label && !part.keys)) return part.height;
      if (part.compact && part.label === "" &&
          ["item", "readout", "number", "integer", "length"].includes(part.type)) return fieldSize.height;
      throw TypeError("A circuit needs fixed-height controls");
    }
    let height = 0;
    const centers = rows.map((row, index) => {
      if (row.length > 2 || (row.length === 2 && !row[0]?.legend))
        throw TypeError("Supply one control and an optional leading legend per circuit row");
      const size = heightOf(row.at(-1), true);
      if (size < fieldSize.height) throw RangeError("A circuit row must fit its jack");
      if (index) height += spacing.normal;
      height += size;
      return height - size / 2;
    });
    const inputs = rows.every(row => row.length === rows[0].length)
      ? ui.grid(rows, { rowGap: "normal" })
      : ui.column(rows.map(row => ui.row(row)), { gap: "normal" });
    const face = diagram({ height, centers });
    if (heightOf(face) !== height) throw RangeError("Expected a diagram spanning the input rows");
    return ui.row([inputs, face], joined ? { gap: "joined" } : {});
  }

  function lever({ draw, line }, x, y, sign, scale, driven, color) {
    const tip = sign * 27;
    const rect = (w, cy, h, r, fill, shadow) => draw.rect(
      x - w * scale / 2, y + (cy - h / 2) * scale, w * scale, h * scale,
      { radius: r * scale, fill, ...(shadow ? { shadow } : {}) },
    );
    const disc = (r, fill) => draw.circle(x, y, r * scale, { fill });
    const nut = (r, offset, color) => {
      const points = Array.from({ length: 6 }, (_, i) => {
        const a = Math.PI * i / 3;
        return [x + r * scale * Math.cos(a), y + (offset + r * Math.sin(a)) * scale];
      });
      draw.path("M" + points.join("L") + "Z", { fill: color });
    };
    nut(22, 2.5, "#16191c5e");
    nut(22, 1, "#434b4f");
    nut(21, -0.4, "#f9faf5");
    nut(20, 0.8, "#a0a8ab");
    disc(16.5, linear("#6c7376", "#fbfcf9"));
    disc(14, linear("#13191d", "#41484c"));
    disc(11, linear("#bbc4c5", "#333c3f"));
    disc(8, linear("#353c3f", "#15191b"));
    if (sign) {
      rect(13, tip / 2, Math.abs(tip) + 6, 4, linear("#222a2e", "#464d50", 90));
      rect(10, tip / 2, Math.abs(tip) + 4, 3, linear("#e0e6e5", "#555c5f", 90));
      line(x - 2.5 * scale, y, x - 2.5 * scale, y + tip * scale, "#ffffffaa", 1.8 * scale);
    }
    const grip = nodeCorners.control;
    rect(24.5, tip - sign * 3, 21, grip + 2, "#575952",
      { y: 4 * scale, blur: 4 * scale, color: "#03090d84" });
    rect(23, tip - sign * 3, 19, grip + 1, linear("#ebe5cd", "#8b887e"));
    rect(23, tip, 15, grip + 1, driven ? linear("#c5cbcc", "#687477") : linear("#fefff9", "#aaa99f"));
    const finish = driven ? linear("#e0e5e7", "#a8b4b7")
      : color ? linear(tint(color, 0.24), color) : linear("#ffffff", "#e9e6d9");
    rect(21, tip - 1, 12, grip, finish);
  }

  function latchingSwitch(binding, on) {
    const size = 120, c = size / 2, length = 57;
    const panel = face(size, size, ({ draw, line }) => {
      draw.circle(c, c, 38, { fill: ink, shadow: { y: 4, blur: 6, color: "#12181b91" } });
      const octagon = (r, dy, fill) => {
        const points = Array.from({ length: 8 }, (_, i) => {
          const angle = (2 * i + 1) * Math.PI / 8;
          return [c + r * Math.cos(angle), c + dy + r * Math.sin(angle)];
        });
        draw.path("M" + points.join("L") + "Z", { fill });
      };
      octagon(45, 3, "#444c50");
      octagon(45, 0, "#828c90");
      octagon(44, -1, "#fbfcf8");
      octagon(42, 0, "#b9c1c3");
      const disc = (radius, fill) => draw.circle(c, c, radius, { fill });
      disc(30, linear("#737e82", "#f9faf6"));
      disc(27, "#121a1c");
      draw.circle(c, c, 25.5, {
        fill: on ? linear("#16c63c", "#70ff83") : linear("#192a29", "#425754"),
        ...glow(binding, on, "#32ef50", 6, 0x88),
      });

      const ball = 17, radius = 10;
      const tilt = travel(binding, on ? -1 : 1) * Math.PI / 4;
      const rise = Math.cos(tilt), run = Math.sin(tilt);
      const joint = Math.sqrt(ball * ball - radius * radius);
      const axis = s => c + s * run;
      const root = axis(joint), end = axis(length);
      const ry = radius * rise, top = Math.min(root, end) - ry;
      const height = Math.abs(end - root) + 2 * ry;

      const seatHeight = 2;
      const opening = Math.sqrt(ball * ball - seatHeight * seatHeight);
      disc(21, linear("#f7faf7", "#4b575b", 135));
      disc(20, linear("#cbd1d1", "#839093", 135));
      disc(opening + 1, linear("#596569", "#f3f6f3", 135));

      const dx = 0.16, dy = 0.13;
      disc(opening, linear("#a8b3b6", "#1c2428", 135));
      draw.circle(c - ball * dx * 2, c - ball * dy * 2, 6, {
        shadow: { blur: 4.5, color: "#ffffffef" },
      });
      for (const width of [1.6, 1.2, 0.8, 0.4]) {
        draw.circle(c, c, opening, { stroke: "#10171a2e", strokeWidth: width });
      }
      for (let i = 0; i <= 8; i++) {
        const s = joint + (length - joint) * i / 8, z = s * rise;
        draw.circle(c + z * dx, axis(s) + z * dy, ry, {
          shadow: { blur: 1 + z * 0.06, color: "#08101450" },
        });
      }

      draw.rect(c - radius, top, 2 * radius, height, {
        radius: radius - 1, fill: linear("#718186", "#273337", 90),
      });
      draw.rect(c - radius + 1, top + 0.5, 2 * radius - 2, height - 1, {
        radius: radius - 2, fill: linear("#f5f9f9", "#405054", 90),
      });
      if (Math.abs(end - root) > 0.01) line(c - 5, root, c - 5, end, "#ffffffcb", 2);
      draw.rect(c - radius, top, 2 * radius, height, {
        radius: radius - 1, fill: linear("#14222668", "#14222600", tilt < 0 ? 0 : 180),
      });

      const rim = (r, y) => {
        const arc = `a${r} ${r * rise} 0 0 1 `;
        return `M${c - r} ${y}${arc}${2 * r} 0${arc}${-2 * r} 0Z`;
      };
      draw.path(rim(radius, end), { fill: "#566063" });
      draw.path(rim(radius - 0.8, end - 0.4), { fill: "#fcfffe" });
      draw.path(rim(radius - 1.2, end + 0.15), { fill: tilt < 0 ? "#ccd4d4" : "#a3afb3" });
      draw.circle(c - 2, end - 1, 4, { shadow: { blur: 3, color: "#ffffffab" } });
    });
    return ui.fixed(size, size, panel.cursor("grab").onDrag(ui.flick(binding)));
  }

  const compactLeverHeight = 66;
  function toggle(binding, value, { compact = false, driven = false, color } = {}) {
    const width = compact ? 40 : 128, height = compact ? compactLeverHeight : 112;
    const panel = face(width, height, p => {
      const x = width / 2, size = compact ? 11 : 14;
      const print = driven ? "#586568" : ink;
      const sign = travel(binding, value == null ? 0 : value ? -1 : 1);
      lever(p, x, height / 2, sign, compact ? 0.6 : 1, driven, color);
      p.text(x, size, "1", print, size);
      p.text(x, height - 3, "0", print, size);
    });
    panel.cursor("grab").onDrag(ui.flick(binding));
    return ui.fixed(width, height, panel);
  }

  function legend(label, width, height = 28) {
    if (width === undefined) return ui.legend(label);
    return ui.fixed(width, height, gp.row().sizeFull().justifyCenter()
      .child(gp.text(label).truncate().fontSize(13).weight(600).color(legendInk)));
  }

  function indicator(value, color = mint) {
    return plate(22, p => p.lamp(11, 11, value, 6, color), 22);
  }

  function switchRow(binding, value, label, options = {}) {
    return { ...toggle(binding, value, { ...options, compact: true }), label };
  }

  function momentaryKey(binding, down, label, { driven = false, red = false, width = 94 } = {}) {
    const height = 34, r = nodeCorners.control;
    const panel = face(width, height, ({ draw, text }) => {
      const y = travel(binding, down ? 5 : 2, down ? 85 : 215);
      draw.rect(0, 0, width, height, { radius: r + 3, fill: linear("#727b7e", "#ffffff") });
      draw.rect(1, 1, width - 2, height - 2, { radius: r + 2, fill: "#24292c" });
      draw.rect(3, y, width - 6, 30 - y, { radius: r, fill: red ? "#721714" : "#828481" });
      const fill = red
        ? (down ? linear("#891a19", "#bd302a") : linear("#da4137", "#ae211e"))
        : (down ? linear("#b4b7b5", "#dddeda") : linear("#fffef8", "#deded7"));
      const stroke = red ? (down ? "#771715" : "#ff9283") : (down ? "#888f90" : "#ffffff");
      draw.rect(3, y, width - 6, 25, { radius: r, fill, stroke, strokeWidth: 0.8 });
      text(width / 2, y + 17, label, red ? "#ffffff" : driven ? "#697579" : ink, 13);
    });
    if (!driven) panel.cursor("pointer").onPress(ui.hold(binding));
    return ui.fixed(width, height, panel);
  }

  function trigger(binding, down) {
    const size = 124, c = size / 2;
    const collar = c - 7, cap = collar - 9;
    const panel = face(size, size, ({ draw, path }) => {
      const lift = travel(binding, down ? 1 : 7, down ? 85 : 215);
      const top = c - lift;
      draw.circle(c, c, collar, { fill: linear("#383a39", "#111210"), shadow: {
        y: 3, blur: 4, color: "#10141766",
      } });
      draw.circle(c, c, collar - 3, { fill: "#0b0c0b", stroke: "#55554a" });

      draw.circle(c, c, cap, { fill: "#810f0b", shadow: {
        y: lift, blur: lift + 2, color: "#150500b0",
      } });
      draw.circle(c, top, cap, { fill: linear("#ff7658", "#bf170c"), stroke: "#b81d0a" });
      draw.circle(c, top, cap - 2, { fill: linear("#ff4125", "#e71b0d"), stroke: "#ff5d3c" });
      for (const r of [cap * 0.4, cap * 0.68]) {
        for (const offset of [1, 0]) {
          let arcs = "";
          for (let i = 0; i < 3; i++) {
            const angle = (i * 2 + 1) * Math.PI / 3;
            const at = a => pathPoint(c + r * Math.cos(a), top + offset + r * Math.sin(a));
            arcs += "M" + at(angle - 0.84);
            for (let j = 1; j <= 12; j++) arcs += "L" + at(angle - 0.84 + j * 0.14);
          }
          path(arcs, offset ? "#ffab7d64" : "#b8190d80", 1.3);
        }
      }
    });
    return ui.fixed(size, size, panel.cursor("pointer").onPress(ui.hold(binding)));
  }

  function dialFace(p, angle, { x, y, r, endless = false }) {
    const { draw, line } = p;
    const point = (a, radius) => [x + radius * Math.cos(a), y - radius * Math.sin(a)];
    draw.circle(x, y, r + 2, { fill: linear("#5d6162", "#ffffff") });
    draw.circle(x, y, r, { fill: "#171c1f", shadow: { y: 3, blur: 5, color: "#1013179c" } });
    draw.circle(x, y - 1, r - 1, { fill: linear("#53595d", "#13191b") });
    const teeth = r > 30 ? 44 : 32;
    let flutes = "";
    for (let i = 0; i < teeth; i++) {
      const a = (angle ?? 0) + (i / teeth) * Math.PI * 2;
      flutes += "M" + pathPoint(...point(a, r * 0.79)) + "L" + pathPoint(...point(a, r - 1.7));
    }
    p.path(flutes, "#0a101380", 1.4);
    draw.circle(x, y, r * 0.84, { fill: linear("#171b1f", "#53595b") });
    draw.circle(x, y, r * 0.78, { fill: linear("#ffffff", "#757c7e") });
    const cap = r * 0.72;
    draw.circle(x, y, cap, { fill: linear("#afb4b5", "#c9cbc8", 157) });
    for (let i = 1; i <= 9; i++) {
      const spread = 0.012 * i * i;
      const sector = a => {
        const begin = pathPoint(...point(a - spread, cap)), end = pathPoint(...point(a + spread, cap));
        return `M${x} ${y}L${begin}A${cap} ${cap} 0 0 0 ${end}Z`;
      };
      draw.path(sector(Math.PI / 2) + sector(-Math.PI / 2), { fill: "#ffffff1c" });
    }
    if (angle == null) return;
    if (endless) {
      const center = point(angle, r * 0.44);
      draw.circle(...center, r * 0.21, { fill: linear("#52585c", "#f8f9f6") });
      draw.circle(...center, r * 0.17, { fill: linear("#73797d", "#c5cacb") });
    } else {
      line(...point(angle, r * 0.24), ...point(angle, r * 0.74), ink, 3);
    }
    line(...point(angle, r * 0.81), ...point(angle, r * 0.99), "#ff973e", 3.2);
  }

  function ticks({ path }, x, y, r, n, start = 0, arc = 2 * Math.PI, major = 3) {
    let heavy = "", light = "";
    for (let i = 0; i <= n; i++) {
      if (i === n && arc === 2 * Math.PI) break;
      const a = start + arc * i / n;
      const c = Math.cos(a), s = -Math.sin(a), big = i % major === 0;
      const to = radius => pathPoint(x + c * radius, y + s * radius);
      const mark = "M" + to(r) + "L" + to(r + (big ? 6 : 3));
      if (big) heavy += mark;
      else light += mark;
    }
    if (light) path(light, "#737a7c", 1.1);
    if (heavy) path(heavy, ink, 1.8);
  }

  function knob(binding, value, { min, max, step = 0.1, size = 84, turn = 10 } = {}) {
    const bounded = min != null && max != null;
    const arc = Math.PI * 1.5, start = Math.PI * 1.25;
    const a = !Number.isFinite(value) ? null : bounded
      ? start - arc * clamp((value - min) / (max - min))
      : Math.PI / 2 - (value % turn) / turn * Math.PI * 2;
    const x = size / 2, r = x - 12;
    const panel = face(size, size, p => {
      if (bounded) ticks(p, x, x, r + 5, 20, start, -arc, 5);
      else ticks(p, x, x, r + 5, 30);
      dialFace(p, a, { x, y: x, r, endless: !bounded });
    });
    return ui.fixed(size, size, panel.cursor("ns-resize").onDrag(ui.scrub(binding, { min, max, step })));
  }

  function keycap(down, color) {
    const radius = nodeCorners.control, width = 2 * radius;
    return face(width, 30, ({ draw }) => {
      const y = down ? 2 : 0;
      draw.rect(0, 0, width, 30, { radius, fill: down ? "#171d1e" : "#878c8c" });
      draw.rect(0, y, width, 27, {
        radius,
        fill: down ? linear(tint(color, -0.21), color) : linear(color, tint(color, -0.15)),
        stroke: down ? "#080d0f66" : "#ffffff77", strokeWidth: 0.8,
      });
    }).absolute().inset(0);
  }

  const hexColor = value => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite)
    ? "#" + value.slice(0, 3).map(c => Math.round(clamp(c) * 255).toString(16).padStart(2, "0")).join("") : null;
  const captionHeight = 26, lensHeight = width => width > 126 ? 66 : 84;
  function colorLamp(value, hex, width, live = false) {
    const y = lensHeight(width) / 2, height = 2 * y + (hex ? captionHeight : 0);
    const color = hexColor(value), long = width > 126;
    return face(width, height, p => {
      const { draw, line, text } = p, x = width / 2;
      const h = long ? y - 3 : Math.min(y - 4, x - 1), w = long ? x - 2 : h, ear = long ? 17 : 0;
      const ring = (inset, fill, shadow, ends = ear, lift = 0) => draw.rect(x - w + ends + inset, y - h + inset - lift,
        2 * (w - ends - inset), 2 * (h - inset), { radius: (long ? 13 : h) - inset, fill, ...(shadow ? { shadow } : {}) });
      const glow = color ? Math.max(...[1, 3, 5].map(i => parseInt(color.slice(i, i + 2), 16))) / 255 : 0;
      ring(0, "#20272a", p.cast(1.6), 0);
      ring(0.7, linear("#fbfcf9", "#7c888c"), undefined, 0);
      if (long) for (const side of [-1, 1]) p.screw(x + side * (w - 11.5), y, 5);
      ring(5, linear("#4d585c", "#e4e9e8"));
      ring(6.2, "#07090a");
      ring(7.4, color ? tint(color, -0.22) : linear("#1c2729", "#465757"), glow ? { blur: 8 * glow, color: color + "b0" } : undefined);
      if (color) ring(8.5, color, undefined, ear, 1);
      if (!color) line(x - 9, y, x + 9, y, low, 2);
      else if (long) draw.rect(x - w + 34, y - h + 12, 2 * w - 68, 4, { radius: 2, fill: "#ffffff40" });
      else draw.circle(x - h * 0.26, y - h * 0.32, h * 0.1, { fill: "#ffffff", shadow: { blur: 5, color: "#ffffffa0" } });
      if (hex) {
        p.well(0, height - 22, width, 22);
        text(x, height - 6.5, color ? color.toUpperCase() : "—", !color ? low : live ? mint : ivory, 12.5, "middle", width - 10);
      }
    });
  }
  const colorFace = (value, hex, width, live) => {
    const lamp = colorLamp(value, hex, width, live);
    return lamp.build(width, lensHeight(width) + (hex ? captionHeight : 0)).canvas;
  };
  function unlit(width = fieldSize.width) {
    return ui.fixed(width, lensHeight(width), colorLamp(null, false, width));
  }

  function channels(key, { editable = false, hex = true, width = hex ? 84 : fieldSize.width } = {}) {
    if (editable) return ui.ports(ui.colorEditor(key), { output: key });
    if (width < 24) throw RangeError("Color lamp is too narrow");
    const options = { meterWidth: width, hideHex: !hex }, lens = lensHeight(width);
    const at = lens / (2 * (lens + (hex ? captionHeight : 0)));
    const widget = ui.color(ui.output(key), options);
    return ui.ports(widget, { output: key, at });
  }

  function clip() {
    const width = fieldSize.width, height = 30, x = width / 2;
    return ui.fixed(width, height, face(width, height, p => {
      const { draw, line } = p;
      p.wire(`M${x - 17} 14V7q0-5 5-5h24q5 0 5 5v7`, 4.6);
      const plate = (left, top, w, h, radius) => {
        draw.rect(left, top, w, h, { radius, fill: "#39454a", shadow: p.cast(1.4) });
        draw.rect(left + 0.8, top + 0.8, w - 1.6, h - 1.6, { radius: radius - 0.7, fill: gp.linear("#ffffff", "#8f9b9f") });
      };
      plate(1, 17.2, width - 2, 12.6, 3);
      line(4, 26.4, width - 4, 26.4, "#6b787c", 1);
      line(4, 27.5, width - 4, 27.5, "#eef2f1", 1);
      plate(x - 46, 9, 92, 16, 4.5);
      for (const side of [-1, 1]) p.disc(x + side * 35, 17, 3.6, "steel", { shadow: false });
    }));
  }

  function reading(key, field, options) {
    const { unit = "", format = options.profile ?? "default" } = options;
    return ui.readout(ui.input(key), { ...field, unit, format });
  }
  function incoming(key, label, options = {}) {
    return ui.ports(reading(key, { label }, options), { input: key });
  }
  function field(context, control, label = control.label) {
    const key = control.binding;
    if (Object.hasOwn(context.config, key) && ["integer", "number", "slider"].includes(control.type))
      return control;
    return context.ports[key]?.connected ? incoming(key, label ?? key, control) : control;
  }
  function number(context, key, options = {}) {
    if (typeof context === "string") return ui.number(context, key);
    return field(context, ui.number(key, options));
  }
  function numberFace(context, key, options, paint) {
    const { width = fieldSize.width, height = 44, header = 0, ...settings } = options;
    if (typeof paint !== "function") throw TypeError("Expected a number face painter");
    if ("inlineEntry" in settings && typeof settings.inlineEntry !== "boolean")
      throw TypeError("Expected a boolean inlineEntry option");
    if (!Number.isFinite(header) || header < 0 || height - header < fieldSize.height)
      throw RangeError("A number face needs room for a field below its header");
    if (settings.path && (typeof hostGestures === "undefined" || !hostGestures.entryPath))
      settings.inlineEntry = false;
    const control = ui.number(key, { ...settings, standalone: true });
    const value = valueAt(sample(context, key), control.path), connected = context.ports[key]?.connected ?? false;
    const { text, unit } = formatField(control.profile, value, control, connected);
    const center = (header + height) / 2;
    const color = value == null ? dim : connected ? mint : amber;
    const draft = context.entry;
    let entryStops;
    const entry = settings.inlineEntry && !connected && draft?.key === key &&
      (draft.path ?? "") === (control.path ?? "") ? inlineNumberEntry(draft, stops => { entryStops = stops; }) : null;
    const panel = face(width, height, p => paint(p, { value, text, unit, connected, color, center, entry }));
    return {
      ...control, face: panel.build(width, height).canvas, faceHeader: header,
      ...(entryStops && { entryStops }),
      guides: { input: center / height, output: center / height },
    };
  }
  function scaleField(context, key, label, { width = 264, span, pitch = 1, inactive = false, ...options } = {}) {
    const height = 32, left = 76, right = width - 96;
    const paint = (p, { value, connected, entry, text, unit }) => {
      const { draw, line } = p, live = !inactive && Number.isFinite(value);
      const print = inactive ? "#838e8d" : ink;
      draw.rect(0, 1.5, width, height - 3, { radius: 4, fill: "#eceadf", stroke: "#8b928e", strokeWidth: 1 });
      p.text(10, 21, label, print, 13, "start");
      if (right > left + 25) {
        const length = right - left, middle = (left + right) / 2;
        const x = span && live ? left + length * clamp((value - span[0]) / (span[1] - span[0])) : middle;
        const spacing = span ? length / 20 : 5;
        const origin = span ? left : middle - (live ? value % (pitch * 10) / pitch * spacing : 0);
        let marks = "";
        for (let i = Math.ceil((left - origin) / spacing); i <= (right - origin) / spacing + 1e-8; i++) {
          const h = i % 5 ? 5 : 10;
          marks += `M${pathPoint(origin + i * spacing, 23)}v-${h}`;
        }
        p.path(marks, live ? "#69695f" : "#b4bbb8", 1);
        if (live) {
          const color = connected ? "#167863" : "#b23b23";
          line(x, 11, x, 24, color, 1.6);
          draw.path(`M${x - 3.4} 7h6.8L${x} 12Z`, { fill: color });
        }
      }
      const box = width - 85;
      draw.rect(box, 4, 80, 24, { radius: 3, fill: inactive ? "#d2d6d2" : connected ? "#c3d9d2" : "#fffdf3",
        stroke: entry ? "#b23b23" : "#b4b7ad" });
      p.number(value, { x: box + 5, width: 70, slots: 1, size: 15, compact: true, unit, unitColor: print,
        color: connected ? "#145947" : print, token: text, entry });
    };
    if (inactive) return ui.fixed(width, height, face(width, height, p => paint(p, { value: null })));
    return numberFace(context, key, { width, height, inlineEntry: true, ...options }, paint);
  }
  function numberRows(context, rows) {
    return ui.column(rows.map(([key, label, options = {}]) => number(context, key, { ...options, label })));
  }
  function vectorRows(context, rows, { axes = ["X", "Y"], label = 56 } = {}) {
    const head = (height, text) => label ? [ui.fixed(label, height, gp.row().sizeFull()
      .child(gp.text(text).truncate().fontSize(13).weight(600).color(legendInk)))] : [];
    const letters = ui.row([...head(14, ""), ...axes.map((axis, i) => ui.fill({ width: 80, height: 14 },
      gp.row().sizeFull().justifyCenter().child(gp.text(axis).fontSize(13).weight(700).color(axisInk[i]))))]);
    const lines = rows.map(([key, name, options = {}]) => {
      const value = context.config[key], driven = context.ports[key]?.connected;
      const step = options.step === undefined ? {} : { step: options.step };
      const fields = !Array.isArray(value) ? [ui.number(key, { ...options, label: "" })]
        : driven && typeof context.ports[key].value === "number" ? [ui.readout(ui.input(key), { ...options, label: "", compact: true })]
        : axes.map((_, index) => ({
          type: "channel", key, index, label: "", rgb: false, editable: true, compact: true, ...step,
        }));
      return ui.ports(ui.row([...head(fieldSize.height, name), ...fields]), { input: key });
    });
    return ui.column([ui.column([letters, lines[0]], { gap: "tight" }), ...lines.slice(1)], { gap: "normal" });
  }
  function axisRows(key, caption, axes = ["X", "Y"]) {
    const rows = axes.map((label, index) => ui.ports(
      { type: "channel", key, index, label, rgb: false, editable: true }, { input: key + "." + label.toLowerCase() }));
    return ui.details(rows, { id: "axes:" + key, label: caption + " " + axes.join(" "), components: true });
  }

  function source(key, control) {
    return ui.ports(control, { output: key });
  }
  function encoder(context, key, { output = key, ...options } = {}) {
    const { min, max, step = 0.025 } = options;
    const controls = ui.row([
      knob(key, sample(context, key), { min, max, step, size: 82 }),
      ui.number(key, { ...options, standalone: true }),
    ]);
    return ui.ports(controls, output ? { output } : { input: key });
  }
  function addInput(input) {
    return ui.ports(ui.field(gp.row()), { input });
  }
  function inputLabel(input, label) {
    const caption = gp.text(label).truncate().fontSize(12).weight(600).color(legendInk);
    return ui.ports(ui.field(gp.row().child(caption)), { input });
  }
  function bank(binding, options, { labels = options, color = amber, width, value, locked = false } = {}) {
    const strip = { options, labels, color, wrap: false, ...(width && { width }) };
    return binding?.type === "action" ? select({ ...strip, action: binding, locked }, value, locked) : ui.select(binding, strip);
  }
  function springKeys(keys, { width = fieldSize.width } = {}) {
    const cap = "#efeee6", bed = gp.row().sizeFull().padding(keyPadding).gap(1).rounded(keyBedRadius).bg("#202628").overflowHidden();
    for (const [action, label, locked] of keys) {
      const key = gp.row().absolute().inset(0).justifyCenter()
        .child(keycap(false, locked ? "#a9b1b2" : cap))
        .child(gp.text(label).truncate().color(locked ? "#6c777b" : ink).weight(600).fontSize(13));
      const press = typeof action === "string" ? ui.action(action) : action;
      if (press.type === "action" || !locked) key.onPress(press);
      if (locked) key.cursor("OperationNotAllowed");
      else key.cursor("pointer").hover({ opacity: 0.93 }).active({ inset: { top: "2px", bottom: "-2px" } });
      bed.child(gp.div().flex1().minWidth(0).height("100%").relative().overflowHidden().rounded(nodeCorners.control).child(key));
    }
    return ui.fill({ width, height: 34 }, bed);
  }
  function sheets(context, binding, groups, { width = fieldSize.width, columns = 2, color = amber } = {}) {
    const caption = 21, pitch = 27, rows = Math.max(...groups.map(({ options }) => Math.ceil(options.length / columns)));
    const bed = (width - (groups.length - 1) * spacing.normal) / groups.length, cell = (bed - 2 * keyPadding) / columns;
    const height = caption + rows * pitch + 2 * keyPadding, left = i => i * (bed + spacing.normal);
    const driven = context.ports[binding]?.connected ?? false, value = sample(context, binding);
    const board = gp.div().sizeFull().relative().child(face(width, height, ({ draw, path }) => {
      groups.forEach(({ options }, g) => {
        const x = left(g), y = caption, h = height - caption, inner = nodeCorners.control;
        draw.rect(x, y, bed, h, { radius: keyBedRadius, fill: "#202628" });
        draw.rect(x + keyPadding, y + keyPadding, bed - 2 * keyPadding, h - 2 * keyPadding, { radius: inner, fill: "#f7f3e4" });
        draw.rect(x + keyPadding, y + keyPadding, bed - 2 * keyPadding, 8, { radius: inner, fill: linear("#0b101380", "#0b101300") });
        let rules = "";
        for (let i = 0; i < options.length; i++) {
          const cx = x + keyPadding + (i % columns) * cell, cy = y + keyPadding + Math.floor(i / columns) * pitch;
          if (i % columns) rules += `M${cx} ${cy + 7}v${pitch - 14}`;
          if (i >= columns) rules += `M${cx + 9} ${cy}h${cell - 18}`;
        }
        path(rules, "#8c897780", 1);
      });
    }).absolute().inset(0));
    let frame = null;
    groups.forEach(({ label, options }, g) => {
      board.child(gp.row().absolute().left(left(g)).top(0).size(bed, 16).justifyCenter()
        .child(gp.text(label).truncate().fontSize(13).weight(600).color(legendInk)));
      options.forEach(([name, print], i) => {
        const x = left(g) + keyPadding + (i % columns) * cell, y = caption + keyPadding + Math.floor(i / columns) * pitch;
        if (name === value) frame = [x, y];
        board.child(gp.row().absolute().left(x).top(y).size(cell, pitch).justifyCenter()
          .cursor("pointer").hover({ bg: "#ffb45c33" }).onPress(ui.set(binding, name))
          .child(gp.text(print).fontSize(13).weight(600).color(ink)));
      });
    });
    if (frame) board.child(gp.div().absolute()
      .left(travel(binding + ".x", frame[0])).top(travel(binding + ".y", frame[1])).size(cell, pitch)
      .child(selectorFrame(frameColor(color, driven))));
    return ui.ports(ui.fixed(width, height, board), { input: binding, at: (caption + height) / 2 / height });
  }

  return Object.freeze({
    ink, alloy, ivory, glass, mint, amber, low, dim, grid, axisInk, tone, tint, sample, short, travel,
    face, portCap, plate, screen, circuit, operand, legend, indicator, compactLeverHeight, switchRow, toggle, latchingSwitch,
    momentaryKey, trigger, knob, ticks, dialFace,
    field, number, numberFace, scaleField, numberRows, vectorRows, axisRows, readout: numericReadout, formatNumber,
    source, encoder, incoming, addInput, inputLabel, bank, springKeys, sheets, keycap, colorFace, channels, unlit, clip,
    ...meters(pathPoint), ...relays(pathPoint, glow), ...scopes(pathPoint), ...curves(pathPoint),
    ...pictures(),
  });
})();
