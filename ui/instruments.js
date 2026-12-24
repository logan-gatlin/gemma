const instruments = (() => {
  const { on, ...prints } = goods(), { ink, legend, ivory, glass, mint, amber, red, jack } = host, [clear] = host.checks, paper = "#f1ecdb", odd = "#b04e00";
  const low = "#b1c4c4", dim = "#597074", grid = "#2c4345";
  const axisInk = ["#a53527", "#17623a", "#19538e"], axisGlow = ["#ff7a66", "#5fdc92", "#6fb4ff"];
  const linear = gp.linear;
  const clamp = n => Math.max(0, Math.min(1, n));
  function travel(key, target, ms = 300, state = target) {
    if (!Number.isFinite(target) || !Number.isFinite(ms) || ms < 0)
      throw RangeError("Expected a finite position and nonnegative travel time");
    const frame = currentMotion();
    if (!frame || frame.still) return target;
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

  const tint = (color, fraction) => gp.blend(color, fraction < 0 ? "#000000" : "#ffffff", Math.abs(fraction));
  const tone = value => value == null ? dim : value === false ? low : mint;
  const sample = ({ config, ports }, key) => ports[key]?.connected ? ports[key].value : config[key];

  function well(draw, x, y, w, h, r = corners.display) {
    draw.rect(x, y, w, h, { radius: r, fill: linear("#676d6e", "#ffffff") });
    draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: r - 1, fill: linear("#090f10", "#323c3d") });
    draw.rect(x + 3, y + 3, w - 6, h - 6, {
      radius: r - 3, fill: linear("#101c20", "#1b3031"), stroke: "#0c1517",
    });
    draw.rect(x + 4, y + 4, w - 8, Math.min(h * 0.36, 19), {
      radius: Math.max(1, r - 4), fill: linear("#dbf7ff12", "#efffff00"),
    });
  }

  function slip(draw, x, y, w, h, r = corners.control) {
    draw.rect(x, y, w, h, { radius: r, fill: linear("#59656a", "#ffffff") });
    draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: r - 1, fill: "#fffdf3" });
    draw.rect(x + 1, y + 1, w - 2, 5, { radius: r - 1, fill: linear("#0b101338", "#0b101300") });
  }

  function glow(key, on, color, blur, strength) {
    const share = travel("glow:" + key, on ? strength : 0, on ? 0 : 260);
    return share ? { shadow: { color: gp.fade(color, share), blur } } : {};
  }

  function lamp(draw, x, y, value, radius = 6, color = mint) {
    const on = value != null && value !== false;
    draw.circle(x, y, radius + 1.5, { fill: linear("#000000b0", "#ffffff94") });
    draw.circle(x, y, radius + 0.6, { fill: "#12191b" });
    draw.circle(x, y, radius - 0.8, {
      fill: on ? linear(tint(color, 0.57), color) : linear("#1c2729", "#465757"),
      ...glow(`lamp:${x},${y}`, on, color, Math.min(radius * 1.6, 10), 0.55),
    });
    if (value == null) {
      draw.line(x - radius * 0.42, y, x + radius * 0.42, y, { color: low, width: 1.3, round: true });
    } else {
      draw.circle(x - radius * 0.23, y - radius * 0.35, radius * 0.23, { fill: on ? "#ffffffce" : "#ffffff44" });
    }
  }

  function magnifier(draw, x, y, closer, color) {
    draw.line(x + 4, y + 4, x + 8, y + 7.6, { color, width: 2.4, round: true });
    draw.circle(x, y, 5.6, { stroke: color, strokeWidth: 1.4, fill: "#ffffff90" });
    draw.line(x - 2.6, y, x + 2.6, y, { color, width: 1.4, round: true });
    if (closer) draw.line(x, y - 2.6, x, y + 2.6, { color, width: 1.4, round: true });
  }

  function tools({ draw, width, height }) {
    const text = (x, y, value, color = ivory, size = 14, align = "middle", space, bold = true) => {
      draw.text(x, y, value, { size, color, align, bold, ...(space && { maxWidth: space }) });
    };
    const rail = (x, y, w, h, share, at, [groove, thumb] = ["#0b1416", "#8fa3a6"]) => {
      const long = Math.max(w, h), part = Math.max(18, long * share), start = (long - part) * at;
      draw.rect(x, y, w, h, { radius: 4, fill: groove });
      draw.rect(...h > w ? [x + 1, y + start, w - 2, part] : [x + start, y + 1, part, h - 2], { radius: 3, fill: thumb });
    };
    const note = (words, { x = width / 2, y = height / 2, room = width - 16, color = words === "—" ? dim : low } = {}) => {
      if (words) text(x, y + 4.5, words, color, 13, "middle", room);
    };
    const veil = ({ x = 0, y = 0, width: w = width, height: h = height, ground = glass } = {}) =>
      draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: corners.display - 1, fill: gp.fade(ground, 0.6) });
    const path = (d, stroke, strokeWidth = 2, fill) => draw.path(d, {
      stroke, strokeWidth, round: true, ...(fill ? { fill } : {}),
    });
    const line = (x1, y1, x2, y2, color, width = 1) => draw.line(x1, y1, x2, y2, { color, width, round: true });
    const cross = (x, y, color, r = 3) => path(`M${x - r} ${y - r}l${2 * r} ${2 * r}M${x + r} ${y - r}l${-2 * r} ${2 * r}`, color, 1.6);
    const plus = (x, y, color, r = 5) => path(`M${x - r} ${y}h${2 * r}M${x} ${y - r}v${2 * r}`, color, 1.8);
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
    const span = ([x1, y1], [x2, y2], color, hole = 0) => {
      const long = Math.hypot(x2 - x1, y2 - y1), half = (long - hole) / 2;
      if (long <= 14) return;
      const at = (along, out) => `${x1 + (along * (x2 - x1) - out * (y2 - y1)) / long} ${y1 + (along * (y2 - y1) + out * (x2 - x1)) / long}`;
      path([[[3, 0], [half, 0]], [[long - half, 0], [long - 3, 0]], ...[3, long - 3].map(tip => [-2.5, 0, 2.5].map(out => [out ? tip + (tip === 3 ? 3 : -3) : tip, out]))]
        .map(points => "M" + points.map(point => at(...point)).join("L")).join(""), color, 1.2);
    };
    const head = ([x, y], angle, color) => {
      const [c, s] = [Math.cos(angle), Math.sin(angle)], at = (along, out) => `${(x + along * c - out * s).toFixed(2)} ${(y + along * s + out * c).toFixed(2)}`;
      const shape = `M${at(0, -3.6)}L${at(5, 0)}L${at(0, 3.6)}Z`;
      path(shape, "#0b1013b0", 2.4);
      draw.path(shape, { fill: color });
    };
    const ways = ([x, y], r, color) => [1, -1].forEach(side => head([x + side * (r + 2.5), y], side > 0 ? 0 : Math.PI, color));
    const p = {
      draw, width, height, text, note, rail, veil, path, line, cross, plus, trace, graticule, span, head, ways,
      number: (value, options) => paintNumber({ draw, width, height }, value, options),
      lamp: (...args) => lamp(draw, ...args),
      well: (...args) => well(draw, ...args),
      slip: (...args) => slip(draw, ...args),
      ...materials({ draw, path, line }),
    };
    return Object.assign(p, on(p));
  }

  function sendLamp(control) {
    const size = 22, height = fieldSize.height, light = on => face(size, height, p => p.lamp(size / 2, height / 2, on, 7, amber));
    return ui.fixed(size, height, gp.div().relative().size(size, height).child(light(false))
      .child(light(true).absolute().inset(0).opacity(0).sent({ opacity: 1 }, control)));
  }

  const painted = (width, height, paint) => gp.canvas(args => paint(tools(args)), { width, height });
  const face = (width, height, paint) => painted(width, height, paint).fontFamily("Noto Sans");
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

  const screen = (height, paint, width = fieldSize.width) => ui.fixed(width, height, face(width, height, p => {
    p.well(0, 0, width, height);
    paint(p);
  }));

  function mount(slot, inputs, outputs = {}, roles = {}) {
    let part = slot;
    for (const [input, y] of Object.entries(inputs))
      part = ui.ports(part, { input, at: y / slot.height, ...(roles[input] && { role: roles[input] }) });
    for (const [output, y] of Object.entries(outputs)) part = ui.ports(part, { output, at: y / slot.height });
    return part;
  }

  function round(min, max) {
    const bounded = min != null && max != null, size = 82, x = size / 2, { PI } = Math;
    const point = (angle, reach) => [x + reach * Math.cos(angle), x - reach * Math.sin(angle)];
    return {
      bounded, size, x, point, marks: Array.from({ length: bounded ? 21 : 20 }, (_, i) => i),
      share: value => bounded ? clamp((value - min) / (max - min)) : value % 10 / 10,
      turn: share => PI * (bounded ? 1.25 - 1.5 * share : 0.5 - 2 * share),
      spoke: (angle, from, to) => gp.trail([point(angle, from), point(angle, to)]),
    };
  }
  function knob(binding, value, { min, max, step = 0.1 } = {}) {
    const { bounded, size, x, point, marks, share, turn, spoke } = round(min, max), r = bounded ? x - 12 : x - 10, cap = r * 0.72;
    const live = Number.isFinite(value), { PI } = Math;
    const panel = face(size, size, p => {
      const { draw, line, path } = p;
      const angle = live ? turn(share(value)) : null;
      const spokes = Array.from({ length: 32 }, (_, i) => i / 16 * PI);
      if (bounded) for (const [every, reach, color, weight] of [[1, 8, "#737a7c", 1.1], [5, 11, ink, 1.8]])
        path(marks.filter(i => i % 5 === 0 === every > 1).map(i => spoke(turn(i / 20), r + 5, r + reach)).join(""), color, weight);
      draw.circle(x, x, r + 2, { fill: linear("#5d6162", "#ffffff") });
      draw.circle(x, x, r, { fill: "#171c1f", shadow: { y: 2.5, blur: 3.5, color: "#101317a8" } });
      draw.circle(x, x - 1, r - 1, { fill: linear("#53595d", "#13191b") });
      path(spokes.map(at => spoke(at + (angle ?? 0), r * 0.79, r - 1.7)).join(""), "#0a101380", 1.4);
      draw.circle(x, x, r * 0.84, { fill: linear("#171b1f", "#53595b") });
      draw.circle(x, x, r * 0.78, { fill: linear("#ffffff", "#757c7e") });
      draw.circle(x, x, cap, { fill: linear("#afb4b5", "#c9cbc8", 157) });
      for (let i = 1; i <= 9; i++) {
        const sectors = [PI / 2, -PI / 2].map(at => {
          const [from, to] = [-1, 1].map(side => gp.point(point(at + side * 0.012 * i * i, cap)));
          return `M${x} ${x}L${from}A${cap} ${cap} 0 0 0 ${to}Z`;
        });
        draw.path(sectors.join(""), { fill: "#ffffff1c" });
      }
      if (!live) return;
      if (bounded) line(...point(angle, r * 0.24), ...point(angle, r * 0.74), ink, 3);
      else {
        const dimple = point(angle, r * 0.44);
        draw.circle(...dimple, r * 0.21, { fill: linear("#52585c", "#f8f9f6") });
        draw.circle(...dimple, r * 0.17, { fill: linear("#73797d", "#c5cacb") });
      }
      line(...point(angle, r * 0.81), ...point(angle, r * 0.99), "#ff973e", 3.2);
    });
    return ui.fixed(size, size, panel.cursor("ns-resize").onDrag(ui.scrub(binding, { min, max, step, from: live ? value : undefined })));
  }
  function dial(value, { min, max } = {}) {
    const { bounded, size, x, point, marks, share, turn, spoke } = round(min, max), r = 36, path = r - 13;
    return ui.fixed(size, size, face(size, size, p => {
      p.draw.circle(x, x, r + 2, { fill: linear("#676d6e", "#ffffff") });
      p.draw.circle(x, x, r + 1, { fill: linear("#090f10", "#323c3d") });
      p.draw.circle(x, x, r - 1, { fill: linear("#101c20", "#1b3031"), stroke: "#0c1517" });
      for (const [every, reach, color, weight] of [[1, 8, dim, 1.1], [5, 9.5, low, 1.6]])
        p.path(marks.filter(i => i % 5 === 0 === every > 1).map(i => spoke(turn(i / 20), r - reach, r - 4)).join(""), color, weight);
      if (!Number.isFinite(value)) return p.line(x - 7, x, x + 7, x, dim, 2);
      const at = share(value), angle = turn(at);
      if (bounded && at) p.path(`M${gp.point(point(turn(0), path))}A${path} ${path} 0 ${at > 2 / 3 ? 1 : 0} 1 ${gp.point(point(angle, path))}`, mint, 4);
      p.line(...point(angle, bounded ? r - 9 : 6), ...point(angle, r - 4), mint, 2.6);
    }).cursor("OperationNotAllowed"));
  }
  function gauge({ draw, line }, x, y, w, h, share) {
    const tall = h > w;
    draw.rect(x, y, w, h, { radius: 3, fill: linear("#101a1e", "#243537"), stroke: "#101718", strokeWidth: 1, shadow: { y: 1, blur: 0.5, color: "#ffffffdc" } });
    for (let i = 0; i <= 10; i++) {
      const long = i % 5 ? 3 : 6, at = 2 + ((tall ? h : w) - 4) * i / 10;
      if (tall) line(x + w - 3 - long, y + at, x + w - 3, y + at, low, 1);
      else line(x + at, y + h - 1 - long, x + at, y + h - 1, low, 1);
    }
    const full = (tall ? h : w) - 4;
    if (share) draw.rect(...tall ? [x + 4, y + 2 + full * (1 - share), 7, full * share] : [x + 2, y + 3, full * share, 5], { radius: 1.5, fill: mint });
  }

  function keycap(color) {
    const radius = corners.control, width = 2 * radius;
    return face(width, 30, ({ draw }) => {
      draw.rect(0, 0, width, 30, { radius, fill: "#878c8c" });
      draw.rect(0, 0, width, 27, { radius, fill: linear(color, tint(color, -0.15)), stroke: "#ffffff77", strokeWidth: 0.8 });
    }).absolute().inset(0);
  }

  const hexColor = value => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite)
    ? gp.hex(value.slice(0, 3)) : null;
  const track = { width: 264, height: 44, x: 16, y: 15, w: 176, meter: 34 };
  function fader({ at, text = "—", live = false, off = false, mark, meter, drag }) {
    const { width, height, x, y, w } = track, wide = 15, tall = 23, color = live ? mint : amber;
    const panel = face(width, height, p => {
      const { draw, line } = p;
      p.well(0, 0, width, height);
      draw.rect(x - 3, y - 2.5, w + 6, 5, { radius: 2.5, fill: "#070c0d" });
      for (const t of [0, 0.25, 0.5, 1, ...(mark ? [mark] : [])]) line(x + w * t, y + 8, x + w * t, y + (t === mark ? 13 : 11), t === mark ? low : dim, t === mark ? 1.6 : 1);
      meter?.(p, track);
      if (at === undefined) return;
      p.text(width - 13, height / 2 + 5, text, off ? low : color, 14, "end");
      const middle = x + w * at;
      if (live) return draw.rect(x - 2, y - 1.5, w * at + 2, 3, { radius: 1.5, fill: mint });
      draw.rect(middle - wide / 2, y - tall / 2, wide, tall, { radius: 3, fill: linear("#fbfaf3", "#a9afaa"), shadow: p.cast(2) });
      draw.rect(middle - 1.2, y - tall / 2 + 2, 2.4, tall - 4, { fill: color });
    });
    return ui.fixed(width, height, live ? panel.cursor("OperationNotAllowed") : drag ? panel.cursor("ew-resize").onDrag(drag) : panel);
  }
  const slideFader = (at, { dx, shift }) => clamp(at + dx * track.width / track.w * (shift ? 0.1 : 1));

  function colorLamp(value, { width = fieldSize.width } = {}) {
    const height = 66, x = width / 2, y = height / 2, h = y - 3, w = x - 2, ear = 17, color = hexColor(value);
    return ui.fixed(width, height, face(width, height, p => {
      const { draw, line } = p;
      const ring = (inset, fill, shadow, ends = ear, lift = 0) => draw.rect(x - w + ends + inset, y - h + inset - lift,
        2 * (w - ends - inset), 2 * (h - inset), { radius: 13 - inset, fill, ...(shadow ? { shadow } : {}) });
      const glow = color ? Math.max(...[1, 3, 5].map(i => parseInt(color.slice(i, i + 2), 16))) / 255 : 0;
      ring(0, "#20272a", p.cast(1.6), 0);
      ring(0.7, linear("#fbfcf9", "#7c888c"), undefined, 0);
      for (const side of [-1, 1]) p.screw(x + side * (w - 11.5), y, 5);
      ring(5, linear("#4d585c", "#e4e9e8"));
      ring(6.2, "#07090a");
      ring(7.4, color ? tint(color, -0.22) : linear("#1c2729", "#465757"), glow ? { blur: 8 * glow, color: color + "b0" } : undefined);
      if (!color) return line(x - 9, y, x + 9, y, low, 2);
      ring(8.5, color, undefined, ear, 1);
      draw.rect(x - w + 34, y - h + 12, 2 * w - 68, 4, { radius: 2, fill: "#ffffff40" });
    }));
  }

  const edge = 10, grounds = {
    glass: { cut: well, ink: mint, quiet: low, axes: axisGlow, marks: ["#48605e", low], needle: mint },
    paper: { cut: slip, ink, quiet: legend, axes: axisInk, marks: ["#aca892", "#47463c"], needle: "#d83a26" },
  };
  const inkOf = (value, live) => value == null ? dim : grounds[live ? "glass" : "paper"].ink;
  const within = (left, right, field) => ({
    position: "Absolute", inset: edges(0), padding: { left: length(left), right: length(right) }, ...(field === null && { mouse_cursor: "OperationNotAllowed" }),
  });
  function line(value, { width, height, size, left, right, hint, press, color, quiet, field }) {
    const blank = field && !value, text = blank ? hint : value == null ? "—" : prints.legible(value) || "“”", cut = !press ? "Truncate" : text.includes("://") ? "TruncateMiddle" : "TruncateStart";
    return {
      text,
      style: {
        ...within(left, width - right, field), overflow: { x: "Hidden", y: "Hidden" },
        text: { color: blank ? quiet : color, font_size: length(0.9 * size), line_height: length(height), white_space: "Nowrap", text_overflow: { [cut]: "…" } },
      },
      ...(field && { edit: { ...field, text: value } }),
    };
  }
  const signs = {
    folder: ["M6.5 14.6V6.4q0-1 1-1h2.9l1.5 1.7h5.1q1 0 1 1v6.5q0 1-1 1h-9.5q-1 0-1-1z", 1.5],
    again: ["M16.6 8.2A5 5 0 1 0 17 11.4M16.9 5v3.6h-3.6", 1.7],
  };
  function sideKey(press, height) {
    const [sign, weight] = signs[press.type === "action" ? "again" : "folder"], high = height - 6;
    return gp.div().absolute().right(3).top(3).size(24, high).overflowHidden().rounded(corners.control - 1).cursor("pointer").onPress(press)
      .child(gp.div().absolute().inset(0).hover({ opacity: 0.93 }).active({ inset: { top: "1px", bottom: "-1px" } })
        .child(keycap("#efeee6")).child(face(24, high, p => p.path(sign, ink, weight)).absolute().inset(0))).build(24, high);
  }
  function figure(value, { key, unit, format, size, room, right, color, quiet, live, field }) {
    const print = steady(key, value, { format, unit, size, room, least: live ? 11 : 8, ...(!live && { places: 4 }) }), type = print.size, small = gp.round(Math.min(14, unitShare * type));
    const suffix = {
      text: print.unit,
      style: {
        inset: { top: length(gp.round(0.364 * (type - small))) }, margin: { left: length(unitGap) }, text: { color: quiet, font_size: length(small) },
      },
    };
    return {
      text: print.text,
      style: {
        ...within(right - room, edge, field), display: "Flex", align_items: "Center", justify_content: "End",
        text: { color, font_size: length(type), white_space: "Nowrap", font_features: { tnum: 1 } },
      },
      ...(field && { edit: { ...field, text: print.edit } }),
      ...(print.unit && { children: [suffix] }),
    };
  }
  function ruler(draw, from, to, middle, share, { marks, needle }) {
    const parts = to - from < 90 ? 10 : 20, at = i => gp.round(from + (to - from) * i / parts), lines = ["", ""];
    for (let i = 0; i <= parts; i++) lines[share !== null && i <= share * parts + 1e-9 ? 1 : 0] += `M${at(i)} ${middle + 6}v-${i % 5 ? 5 : 9}`;
    lines.forEach((d, i) => { if (d) draw.path(d, { stroke: marks[i], strokeWidth: 1.1 }); });
    if (share !== null) draw.line(at(share * parts), middle - 7, at(share * parts), middle + 8, { color: needle, width: 2, round: true });
  }
  function pane(value, field, look) {
    const { width = fieldSize.width, height = fieldSize.height, size = 15, label = "", sign, span, note, hint, press } = look;
    const typed = hint !== undefined, shown = value ?? note, words = !typed && shown != null && !Number.isFinite(shown), middle = height / 2, live = !field;
    const ground = grounds[live ? "glass" : "paper"], color = value == null && note ? low : inkOf(value, live);
    const long = labelSize * prints.measure(label), above = width >= fieldSize.width && long > width / 2 - edge, tag = above ? 0 : Math.min(long, width / 2 - edge);
    const left = look.inset ?? (tag ? edge + tag + labelGap : edge), end = width - 80, right = width - (press && field ? 34 : edge);
    const from = left + 2, to = end - 8, ruled = span && to - from >= 40, room = ruled ? right - end : right - left;
    const { children: layers = [], ...face } = gp.canvas(({ draw }) => {
      ground.cut(draw, 0, 0, width, height);
      if (tag) paintLabel(draw, edge, middle + 0.364 * size, label, { ...ground, space: tag + 4 });
      if (sign) draw.commands.push(...sign);
      if (ruled) ruler(draw, from, to, middle, Number.isFinite(value) ? clamp((value - span[0]) / (span[1] - span[0])) : null, ground);
      if (words) tools({ draw, width, height }).value(shown, { ...look, x: right - room, y: middle, width: room, height: 1.3 * size, size, color });
    }, { width, height }).build(width, height);
    const print = { ...look, width, height, size, left, right, room, color, quiet: ground.quiet, live, field };
    const { children = [], ...text } = words ? {} : typed ? line(value, print) : figure(value, print);
    children.unshift(...layers);
    if (press && field) children.push(sideKey(press, height));
    if (ruled && field) {
      children.push({
        style: {
          position: "Absolute", inset: { left: 100 * from / width + "%", top: length(0), bottom: length(0) },
          size: { width: 100 * (to - from) / width + "%" }, mouse_cursor: "ResizeLeftRight",
        },
        drag: { ...ui.slide(field.binding, { min: span[0], max: span[1], step: field.rules.step ?? (look.format === "integer" ? 1 : (span[1] - span[0]) / 100) }), path: field.path },
      });
    }
    return { type: "surface", width, height, grow: true, ...(above && { label }), ...(look.unused && { unused: true }), root: { ...face, ...text, children } };
  }
  function ledger(edits, width, height, { strip, rules, paint }) {
    const touched = "#292e3212", sheet = face(width, height, p => {
      p.slip(0, 0, width, height);
      p.draw.rect(...strip, { fill: paper });
      for (const at of rules) p.line(...at, "#d3cdb8");
      paint(p);
    });
    const whole = gp.div().sizeFull().relative().child(sheet.absolute().inset(0));
    const put = (element, x, y, w, h) => whole.child(element.absolute().left(x).top(y).size(w, h));
    const cell = (box, text, edit, { color = ink, size = 14, side } = {}) => put(gp.text(text).paddingX(7).rounded(3).fontSize(size).color(color).truncate()
      .style({ ...(color === odd && { bg: gp.fade(amber, 0.25) }), text: { line_height: length(box[3]), ...(side && { text_align: side }) } })
      .hover({ bg: touched }).edit(edits.binding, { ...edit, action: edits.action }), ...box);
    return {
      whole, put, cell,
      name: (box, name, title, edit, look) => cell(box, name || title, edit, { ...look, color: !name ? "#7b8584" : name === title ? ink : odd }),
      key: (box, press) => put(gp.div().rounded(3).hover({ bg: touched }).cursor("pointer").onPress(press), ...box),
    };
  }
  const inlay = (key, value, look) =>
    new Element(pane(value, { binding: key, path: "", rules: {} }, { ...look, key }).root).size(look.width, look.height);
  function encoder(context, key, { value = sample(context, key), unit, ...rules } = {}) {
    const { min, max, step = 0.025 } = rules, from = Number.isFinite(value) ? value : undefined;
    return ui.row([context.ports[key]?.connected ? dial(value, rules) : knob(key, value, { min, max, step }), ui.number(key, { ...rules, unit, from, label: "", width: 123, height: 43, size: 22 })]);
  }
  function addInput(input) {
    return ui.ports(ui.field(gp.row()), { input });
  }
  function crossKey(press, width, height) {
    return face(width, height, ({ cross }) => cross(width / 2, height / 2, legend))
      .size(width, height).rounded(3).hover({ bg: "#292e3212" }).cursor("pointer").onPress(press);
  }
  function bank(binding, options, { label, labels = options[0] === false ? ["Off", "On"] : options, color = amber, width, value, locked = false } = {}) {
    const strip = { options, labels, color, wrap: false, ...(label && { label }), ...(width && { width }) };
    return binding?.type === "action" ? select({ ...strip, action: binding, locked }, value, locked) : ui.select(binding, strip);
  }
  function springKeys(keys, { width = fieldSize.width, height = 34 } = {}) {
    const bed = gp.row().sizeFull().padding(keyPadding).gap(1).rounded(keyBedRadius).bg("#202628").overflowHidden();
    for (const [action, label, locked] of keys) {
      const words = gp.text(label).color(locked ? "#6c777b" : ink).weight(600), long = 13 * prints.measure(label) > width / keys.length - 20;
      const press = typeof action === "string" ? ui.action(action) : action;
      const key = gp.row().absolute().inset(0).justifyCenter()
        .child(keycap(locked ? "#a9b1b2" : "#efeee6"))
        .children(press.type === "learn" ? [keycap(amber).opacity(0).armed({ opacity: 1 })] : [])
        .child(long ? words.overflowHidden().paddingX(8).fontSize(11).style({ text: { line_clamp: 2, text_align: "Center", line_height: length(13) } })
          : words.truncate().fontSize(13));
      if (press.type === "action" || !locked) key.onPress(press);
      if (locked) key.cursor("OperationNotAllowed");
      else key.cursor("pointer").hover({ opacity: 0.93 }).active({ inset: { top: "2px", bottom: "-2px" } });
      bed.child(gp.div().flex1().minWidth(0).height("100%").relative().overflowHidden().rounded(corners.control).child(key));
    }
    return ui.fill({ width, height }, bed);
  }
  function sheets(context, binding, groups, { width = fieldSize.width, columns = 2, color = amber } = {}) {
    const caption = groups[0].label ? 21 : 0, pitch = 27, rows = Math.max(...groups.map(({ options }) => Math.ceil(options.length / columns)));
    const bed = (width - (groups.length - 1) * spacing.normal) / groups.length, cell = (bed - 2 * keyPadding) / columns;
    const height = caption + rows * pitch + 2 * keyPadding, left = i => i * (bed + spacing.normal);
    const driven = context.ports[binding]?.connected ?? false, value = sample(context, binding);
    const board = gp.div().sizeFull().relative().child(face(width, height, ({ draw, path }) => {
      groups.forEach(({ options }, g) => {
        const x = left(g), y = caption, h = height - caption, inner = corners.control;
        draw.rect(x, y, bed, h, { radius: keyBedRadius, fill: "#202628" });
        plate(draw, x + keyPadding, y + keyPadding, bed - 2 * keyPadding, h - 2 * keyPadding, inner, driven);
        let rules = "";
        for (let i = 0; i < options.length; i++) {
          const cx = x + keyPadding + (i % columns) * cell, cy = y + keyPadding + Math.floor(i / columns) * pitch;
          if (i % columns) rules += `M${cx} ${cy + 7}v${pitch - 14}`;
          if (i >= columns) rules += `M${cx + 9} ${cy}h${cell - 18}`;
        }
        path(rules, driven ? dim : "#8c897780", 1);
      });
    }).absolute().inset(0));
    let frame = null;
    groups.forEach(({ label, options }, g) => {
      if (label) board.child(gp.row().absolute().left(left(g)).top(0).size(bed, 16).justifyCenter()
        .child(gp.text(label).truncate().fontSize(13).weight(600).color(legend)));
      options.forEach(([name, print], i) => {
        const x = left(g) + keyPadding + (i % columns) * cell, y = caption + keyPadding + Math.floor(i / columns) * pitch;
        if (name === value) frame = [x, y];
        board.child(gp.row().absolute().left(x).top(y).size(cell, pitch).justifyCenter()
          .cursor("pointer").hover({ bg: gp.fade(amber, 0.2) }).onPress(ui.set(binding, name))
          .child(gp.text(print).fontSize(13).weight(600).color(!driven ? ink : name === value ? mint : low)));
      });
    });
    if (frame) board.child(gp.div().absolute()
      .left(travel(binding + ".x", frame[0])).top(travel(binding + ".y", frame[1])).size(cell, pitch)
      .child(choiceFrame(color, driven)));
    const plates = ui.fixed(width, height, board);
    return context.ports[binding] ? ui.ports(plates, { input: binding, at: (caption + height) / 2 / height }) : plates;
  }

  return Object.freeze({
    jack, ink, legend, ivory, glass, paper, clear, mint, amber, red, low, dim, grid, odd, axisInk, axisGlow, tone, tint, sample, travel, glow, magnifier, colorHex: hexColor,
    face, painted, portCap, screen, pane, inkOf, inlay, ledger, mount, formatNumber, encoder, addInput, crossKey, bank, springKeys, sendLamp, sheets, fader, slideFader, gauge, colorLamp, colorField: colors.field, colorList: colors.list, colorWheel: colors.wheel, opacityFace: colors.opacity, opacityAt: colors.slide, readHex: colors.read, splitColor: colors.split, joinColor: colors.join, moveColor: colors.moved, ...pictures(), ...reels(), ...pianos(), ...prints,
  });
})();
