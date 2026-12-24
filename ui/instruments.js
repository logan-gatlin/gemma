const instruments = (() => {
  const { on, ...prints } = goods(), ink = "#292e32", legend = "#424b50", ivory = "#f5f4ec";
  const glass = "#142326", mint = "#78edcb", amber = "#ffb45c", red = "#ff9386";
  const low = "#b1c4c4", dim = "#597074", grid = "#2c4345";
  const axisInk = ["#a53527", "#17623a", "#19538e"], axisGlow = ["#ff7a66", "#5fdc92", "#6fb4ff"];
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

  const tint = (color, fraction) => gp.blend(color, fraction < 0 ? "#000000" : "#ffffff", Math.abs(fraction));
  const tone = value => value == null ? dim : value === false ? low : mint;
  const sample = ({ config, ports }, key) => ports[key]?.connected ? ports[key].value : config[key];
  function lacking(ports, keys = Object.keys(ports)) {
    const key = keys.find(key => ports[key].value === null && (ports[key].connected || ports[key].required));
    return key && "No " + ports[key].label.replace(/^[A-Z](?=[a-z])/, letter => letter.toLowerCase());
  }
  const nothing = (ports, key) => ports[key].value?.length === 0 ? "Empty" : lacking(ports, [key]);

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
    const note = (words, { x = width / 2, y = height / 2, room = width - 16, color = words === "—" ? dim : low } = {}) => {
      if (words) text(x, y + 4.5, words, color, 13, "middle", room);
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
    const checks = (x, y, w, h, size = 8) => {
      if (w <= 0 || h <= 0) return;
      let odd = "";
      for (let top = 0, row = 0; top < h; top += size, row ^= 1)
        for (let left = row * size; left < w; left += 2 * size)
          odd += `M${gp.point([x + left, y + top])}h${Math.min(size, w - left)}v${Math.min(size, h - top)}h${-Math.min(size, w - left)}Z`;
      draw.rect(x, y, w, h, { fill: "#e9ebeb" });
      if (odd) draw.path(odd, { fill: "#969fa2" });
    };
    const p = {
      draw, width, height, text, note, path, line, trace, graticule, checks,
      number: (value, options) => paintNumber({ width, height, text, line }, value, options),
      lamp: (...args) => lamp(draw, ...args),
      well: (...args) => well(draw, ...args),
      ...materials({ draw, path, line }),
    };
    return Object.assign(p, on(p));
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

  function mount(slot, inputs, outputs = {}, roles = {}) {
    let part = slot;
    for (const [input, y] of Object.entries(inputs))
      part = ui.ports(part, { input, at: y / slot.height, ...(roles[input] && { role: roles[input] }) });
    for (const [output, y] of Object.entries(outputs)) part = ui.ports(part, { output, at: y / slot.height });
    return part;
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
      draw.path(gp.trail(points, true), { fill: color });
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

  function switchRow(binding, value, label, options = {}) {
    return { ...toggle(binding, value, { ...options, compact: true }), label };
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
      flutes += gp.trail([point(a, r * 0.79), point(a, r - 1.7)]);
    }
    p.path(flutes, "#0a101380", 1.4);
    draw.circle(x, y, r * 0.84, { fill: linear("#171b1f", "#53595b") });
    draw.circle(x, y, r * 0.78, { fill: linear("#ffffff", "#757c7e") });
    const cap = r * 0.72;
    draw.circle(x, y, cap, { fill: linear("#afb4b5", "#c9cbc8", 157) });
    for (let i = 1; i <= 9; i++) {
      const spread = 0.012 * i * i;
      const sector = a => {
        const begin = gp.point(point(a - spread, cap)), end = gp.point(point(a + spread, cap));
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
      const mark = gp.trail([r, r + (big ? 6 : 3)].map(radius => [x + c * radius, y + s * radius]));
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
    return ui.fixed(size, size, panel.cursor("ns-resize").onDrag(ui.scrub(binding, { min, max, step, from: Number.isFinite(value) ? value : undefined })));
  }

  function keycap(color) {
    const radius = nodeCorners.control, width = 2 * radius;
    return face(width, 30, ({ draw }) => {
      draw.rect(0, 0, width, 30, { radius, fill: "#878c8c" });
      draw.rect(0, 0, width, 27, { radius, fill: linear(color, tint(color, -0.15)), stroke: "#ffffff77", strokeWidth: 0.8 });
    }).absolute().inset(0);
  }

  const hexColor = value => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite)
    ? gp.hex(value.slice(0, 3)) : null;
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

  function reading(key, field, options) {
    const { unit = "", format = options.profile ?? "default" } = options;
    return ui.readout(ui.input(key), { ...field, unit, format });
  }
  function incoming(key, label, options = {}) {
    return ui.ports(reading(key, { label }, options), { input: key });
  }
  function field(context, control, label = control.label) {
    const key = control.binding;
    if (Object.hasOwn(context.config, key) && control.type === "number")
      return control;
    return context.ports[key]?.connected ? incoming(key, label ?? key, control) : control;
  }
  function number(context, key, options = {}) {
    if (typeof context === "string") return ui.number(context, key);
    return field(context, ui.number(key, options));
  }
  function numberFace(context, key, options, paint) {
    const { width = fieldSize.width, height = 44, header = 0, port, ...settings } = options;
    if (typeof paint !== "function") throw TypeError("Expected a number face painter");
    if ("inlineEntry" in settings && typeof settings.inlineEntry !== "boolean")
      throw TypeError("Expected a boolean inlineEntry option");
    if (!Number.isFinite(header) || header < 0 || height - header < fieldSize.height)
      throw RangeError("A number face needs room for a field below its header");
    const control = ui.number(key, { ...settings, standalone: true }), { ports } = context;
    const shown = ports[port]?.connected ?? false, connected = shown || (ports[key]?.connected ?? false);
    const held = connected ? ports[key].value : context.config[key], value = Number.isFinite(held) ? held : valueAt(held, control.path);
    const { text, unit } = formatField(control.profile, value, control, connected);
    const center = (header + height) / 2;
    const color = value == null ? dim : connected ? mint : amber;
    const draft = context.entry;
    let entryStops;
    const entry = settings.inlineEntry && !connected && draft?.key === key &&
      (draft.path ?? "") === (control.path ?? "") ? inlineNumberEntry(draft, stops => { entryStops = stops; }) : null;
    const panel = painted(width, height, p => paint(p, { value, text, unit, connected, color, center, entry }));
    if (shown) return ui.fixed(width, height, panel);
    return {
      ...control, face: panel.build(width, height).canvas, faceHeader: header,
      ...(entryStops && { entryStops }),
      guides: { input: center / height, output: center / height },
    };
  }
  function scaleField(context, key, { label, width = fieldSize.width, span, pitch = 1, ...options } = {}) {
    const height = 32, left = label ? 20 + 8 * label.length : 12, right = width - 96;
    const paint = (p, { value, connected, entry, text, unit }) => {
      const { draw, line } = p, live = Number.isFinite(value);
      draw.rect(0, 1.5, width, height - 3, { radius: 4, fill: "#eceadf", stroke: "#8b928e", strokeWidth: 1 });
      if (label) p.text(10, 21, label, ink, 13, "start");
      if (right > left + 25) {
        const length = right - left, middle = (left + right) / 2;
        const x = span && live ? left + length * clamp((value - span[0]) / (span[1] - span[0])) : middle;
        const spacing = span ? length / 20 : 5;
        const origin = span ? left : middle - (live ? value % (pitch * 10) / pitch * spacing : 0);
        let marks = "";
        for (let i = Math.ceil((left - origin) / spacing); i <= (right - origin) / spacing + 1e-8; i++) {
          const h = i % 5 ? 5 : 10;
          marks += `M${gp.point([origin + i * spacing, 23])}v-${h}`;
        }
        p.path(marks, live ? "#69695f" : "#b4bbb8", 1);
        if (live) {
          const color = connected ? "#167863" : "#b23b23";
          line(x, 11, x, 24, color, 1.6);
          draw.path(`M${x - 3.4} 7h6.8L${x} 12Z`, { fill: color });
        }
      }
      const box = width - 85;
      draw.rect(box, 4, 80, 24, { radius: 3, fill: connected ? "#c3d9d2" : "#fffdf3",
        stroke: entry ? "#b23b23" : "#b4b7ad" });
      p.number(value, { x: box + 5, width: 70, slots: 1, size: 15, compact: true, unit, unitColor: ink,
        color: connected ? "#145947" : ink, token: text, entry });
    };
    return numberFace(context, key, { width, height, inlineEntry: true, ...options }, paint);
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
      bed.child(gp.div().flex1().minWidth(0).height("100%").relative().overflowHidden().rounded(nodeCorners.control).child(key));
    }
    return ui.fill({ width, height }, bed);
  }
  function program(context, key, validation) {
    const width = 264, height = 113, { connected, value } = context.ports[key];
    const lines = (value ?? "—").split("\n").slice(0, 5);
    const glass = () => ui.fill({ width, height }, gp.canvas(args => {
      const p = tools(args);
      p.well(0, 0, args.width, height);
      lines.forEach((line, i) => p.text(10, 22 + 19 * i, line, mint, 12, "start", args.width - 20, false));
    }, { width, height }).fontFamily("monospace"));
    return ui.ports(connected ? glass() : ui.textEditor(key, { language: "wgsl", validation,
      page: { width, size: 12, monospace: true, wrap: false, footer: false, hint: "Edit code…" } }), { input: key });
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
        .child(gp.text(label).truncate().fontSize(13).weight(600).color(legend)));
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
      .child(selectorFrame(driven ? "#a9b4b7" : color)));
    const plates = ui.fixed(width, height, board);
    return ui.ports(plates, { input: binding, at: (caption + height) / 2 / height });
  }

  return Object.freeze({
    ink, legend, ivory, glass, mint, amber, red, low, dim, grid, axisInk, axisGlow, tone, tint, sample, lacking, nothing, travel, glow, magnifier, colorHex: hexColor,
    face, portCap, plate, screen, knob, mount, switchRow, toggle, number, numberFace, scaleField, readout: numericReadout, formatNumber,
    encoder, incoming, addInput, bank, springKeys, program, sheets, colorFace, channels, unlit, ...pictures(), ...prints,
  });
})();
