interface PaneLook extends Pane, Digits {
  readonly key?: string; readonly sign?: readonly Command[]; readonly span?: Vector2; readonly note?: string; readonly fault?: string | null; readonly hint?: string; readonly press?: Press; readonly format?: string;
  readonly peers?: Numbers; readonly shape?: Kind; readonly wrong?: boolean; readonly bare?: boolean; readonly color?: string; readonly align?: Align;
}
interface Row extends Omit<PaneLook, "color"> {
  readonly width: number; readonly height: number; readonly size: number; readonly left: number; readonly right: number; readonly room: number; readonly color: string; readonly quiet: string;
  readonly live: boolean; readonly field?: Edited | null;
}
const knobSize = 82;
const { instruments, pane, inkOf, portCap, wrongInk, turning, knobFace, dialFace } = (() => {
  const { on, ...prints } = goods(), { waits, ...panels } = pictures(), { sideKey, ...pushes } = pushKeys(), { ink, legend, ivory, glass, mint, amber, red, jack } = host, paper = "#f1ecdb", odd = "#b04e00", wrongInk = "#b92a1a";
  const low = "#b1c4c4", dim = "#597074", grid = "#2c4345";
  type Axes = Instruments["axisInk"];
  const axisInk: Axes = ["#a53527", "#17623a", "#19538e"], axisGlow: Axes = ["#ff7a66", "#5fdc92", "#6fb4ff"];
  const linear = gp.linear;
  const clamp = (n: number) => Math.max(0, Math.min(1, n));
  const travel: Instruments["travel"] = (key, target, ms = 300, state = target) => {
    if (!Number.isFinite(target) || !Number.isFinite(ms) || ms < 0)
      throw RangeError("Expected a finite position and nonnegative travel time");
    const frame = current().motion;
    if (!frame || frame.still) return target;
    const tracks = frame.tracks ??= new Map();
    key = ownName(frame, key);
    const old = tracks.get(key) as Travel | undefined;
    const at = (part: Travel) => {
      if (part.from === part.to) return part.to;
      const t = (frame.now - part.start) / part.ms;
      return t >= 1 ? part.to : part.to + (part.from - part.to) * (1 - t) ** 3;
    };
    const part: Travel = old && old.state === state ? old : { from: old && ms > 0 ? at(old) : target, to: target, state, start: frame.now, ms };
    part.to = target;
    if (part !== old) tracks.set(key, part);
    if (part.from === target || frame.now >= part.start + part.ms) {
      part.from = target;
      part.ms = 0;
      return target;
    }
    frame.moving = true;
    return at(part);
  };

  const tint = (color: string, fraction: number) => gp.blend(color, fraction < 0 ? "#000000" : "#ffffff", Math.abs(fraction));
  const sample = (context: Face, key: string) => {
    const port = portNamed(context, key);
    return port?.connected ? port.value : context.config[key] ?? null;
  };
  const samples = (context: Face, keys: readonly string[]) => Object.fromEntries(keys.map(key => [key, sample(context, key)]));

  function well(draw: Paper, x: number, y: number, w: number, h: number, r = corners.display) {
    draw.rect(x, y, w, h, { radius: r, fill: linear("#676d6e", "#ffffff") });
    draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: r - 1, fill: linear("#090f10", "#323c3d") });
    draw.rect(x + 3, y + 3, w - 6, h - 6, {
      radius: r - 3, fill: linear("#101c20", "#1b3031"), stroke: "#0c1517",
    });
    draw.rect(x + 4, y + 4, w - 8, Math.min(h * 0.36, 19), {
      radius: Math.max(1, r - 4), fill: linear("#dbf7ff12", "#efffff00"),
    });
  }

  function slip(draw: Paper, x: number, y: number, w: number, h: number, r = corners.control) {
    draw.rect(x, y, w, h, { radius: r, fill: linear("#59656a", "#ffffff") });
    draw.rect(x + 1, y + 1, w - 2, h - 2, { radius: r - 1, fill: "#fffdf3" });
    draw.rect(x + 1, y + 1, w - 2, 5, { radius: r - 1, fill: linear("#0b101338", "#0b101300") });
  }

  function glow(key: string, on: boolean, color: string, blur: number, strength: number) {
    const share = travel("glow:" + key, on ? strength : 0, on ? 0 : 260);
    return share ? { shadow: { color: gp.fade(color, share), blur } } : {};
  }

  function lamp(draw: Paper, value: unknown, x: number, y: number, radius = 6, color = mint) {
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

  function tools({ draw, width, height }: Size & { readonly draw: Drawing }) {
    const text: Tools["text"] = (value, x, y, color = ivory, size = 14, align = "middle", space, bold = true) => {
      draw.text(value, x, y, { size, color, align, bold, ...(space && { maxWidth: space }) });
    };
    const rail: Tools["rail"] = (x, y, w, h, share, at, [groove, thumb] = ["#0b1416", "#8fa3a6"]) => {
      const long = Math.max(w, h), part = Math.max(18, long * share), start = (long - part) * at;
      draw.rect(x, y, w, h, { radius: 4, fill: groove });
      const place: Vector4 = h > w ? [x + 1, y + start, w - 2, part] : [x + start, y + 1, part, h - 2];
      draw.rect(...place, { radius: 3, fill: thumb });
    };
    const note: Tools["note"] = (words, { x = width / 2, y = height / 2, room = width - 16, color } = {}) => {
      if (!words || words === "—" && x === width / 2 && waits(p, y, room, color ?? low)) return;
      text(words, x, y + 4.5, color ?? (words === "—" ? dim : low), 13, "middle", room);
    };
    const veil: Tools["veil"] = ({ y = 0, height: h = height, ground = glass } = {}) =>
      draw.rect(1, y + 1, width - 2, h - 2, { radius: corners.display - 1, fill: gp.fade(ground, 0.6) });
    const path: Tools["path"] = (d, stroke, strokeWidth = 2, fill) => draw.path(d, {
      stroke, strokeWidth, round: true, ...(fill ? { fill } : {}),
    });
    const line: Tools["line"] = (x1, y1, x2, y2, color, width = 1) => draw.line(x1, y1, x2, y2, { color, width, round: true });
    const cross: Tools["cross"] = (x, y, color, r = 3) => path(`M${x - r} ${y - r}l${2 * r} ${2 * r}M${x + r} ${y - r}l${-2 * r} ${2 * r}`, color, 1.6);
    const plus: Tools["plus"] = (x, y, color, r = 5) => path(`M${x - r} ${y}h${2 * r}M${x} ${y - r}v${2 * r}`, color, 1.8);
    const guide: Tools["guide"] = (d, color, weight = 1.6) => {
      path(d, "#0b1013b0", weight + 2);
      path(d, color, weight);
    };
    const trace: Tools["trace"] = (d, color, weight = 2) => {
      path(d, color + "25", weight + 3);
      path(d, color, weight);
    };
    const graticule: Tools["graticule"] = (x1, y1, x2, y2, cols, rows) => {
      let lines = "";
      for (let i = 0; i <= cols; i++) lines += `M${x1 + (x2 - x1) * i / cols} ${y1}V${y2}`;
      for (let i = 0; i <= rows; i++) lines += `M${x1} ${y1 + (y2 - y1) * i / rows}H${x2}`;
      path(lines, grid, 0.8);
    };
    const span: Tools["span"] = (x1, y1, x2, y2, color, hole = 0) => {
      const long = Math.hypot(x2 - x1, y2 - y1), half = (long - hole) / 2;
      if (long <= 14) return;
      const at = (along: number, out: number) => `${x1 + (along * (x2 - x1) - out * (y2 - y1)) / long} ${y1 + (along * (y2 - y1) + out * (x2 - x1)) / long}`;
      const tips = [3, long - 3].map(tip => [-2.5, 0, 2.5].map((out): Vector2 => [out ? tip + (tip === 3 ? 3 : -3) : tip, out]));
      const lines: Vector2[][] = [[[3, 0], [half, 0]], [[long - half, 0], [long - 3, 0]], ...tips];
      path(lines.map(points => "M" + points.map(point => at(...point)).join("L")).join(""), color, 1.2);
    };
    const head: Tools["head"] = (x, y, angle, color) => {
      const [c, s] = [Math.cos(angle), Math.sin(angle)], at = (along: number, out: number) => `${(x + along * c - out * s).toFixed(2)} ${(y + along * s + out * c).toFixed(2)}`;
      const shape = `M${at(0, -3.6)}L${at(5, 0)}L${at(0, 3.6)}Z`;
      path(shape, "#0b1013b0", 2.4);
      draw.path(shape, { fill: color });
    };
    const ways: Tools["ways"] = (x, y, r, color) => [1, -1].forEach(side => head(x + side * (r + 2.5), y, side > 0 ? 0 : Math.PI, color));
    const tools = {
      draw, width, height, text, note, rail, veil, path, line, cross, plus, guide, trace, graticule, span, head, ways,
      number: (value: number | null, options?: Parameters<Tools["number"]>[1]) => paintNumber({ draw, width, height }, value, options),
      lamp: (...args: Parameters<Tools["lamp"]>) => lamp(draw, ...args),
      well: (...args: Parameters<Tools["well"]>) => well(draw, ...args),
      slip: (...args: Parameters<Tools["slip"]>) => slip(draw, ...args),
      ...materials({ draw, path, line }),
    };
    const p: Tools = { ...tools, ...on(tools) };
    return p;
  }

  function sendLamp(control?: string) {
    const size = 22, height = fieldSize.height, light = (on: boolean) => face(size, height, p => p.lamp(on, size / 2, height / 2, 7, amber));
    return ui.fixed(size, height, gp.div().relative().size(size, height).child(light(false))
      .child(light(true).absolute().inset(0).opacity(0).sent(look => look.opacity(1), control)));
  }

  const face = (width: number, height: number, paint: (p: Tools) => void) => gp.canvas(args => paint(tools(args)), { width, height }).fontFamily("Noto Sans");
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

  const screen = (height: number, paint: (p: Tools) => void, width = fieldSize.width) => ui.fixed(width, height, face(width, height, p => {
    p.well(0, 0, width, height);
    paint(p);
  }));

  const mount: Instruments["mount"] = (slot, inputs, outputs = {}) => {
    let part = slot as Widget;
    for (const [input, y] of Object.entries(inputs)) part = ui.ports(part, { input, at: y / slot.height });
    for (const [output, y] of Object.entries(outputs)) part = ui.ports(part, { output, at: y / slot.height });
    return part;
  };

  function round(min?: number, max?: number, x = 41, y = x) {
    const ends = min != null && max != null ? { min, long: max - min } : null, bounded = !!ends, size = 2 * x, { PI } = Math;
    const point = (angle: number, reach: number): Vector2 => [x + reach * Math.cos(angle), y - reach * Math.sin(angle)];
    return {
      bounded, size, x, point, marks: Array.from({ length: bounded ? 21 : 20 }, (_, i) => i),
      share: (value: number) => ends ? clamp((value - ends.min) / ends.long) : Math.abs(value) > 10 ? Math.sign(value) * (1 + Math.log(Math.abs(value) / 10)) : value / 10,
      turn: (share: number) => PI * (bounded ? 1.25 - 1.5 * share : 0.5 - 2 * share),
      spoke: (angle: number, from: number, to: number) => gp.trail([point(angle, from), point(angle, to)]),
    };
  }
  type Span = readonly [min?: number, max?: number];
  function turning(p: Tools, value: unknown, [min, max]: Span, x: number, y: number, r: number, scaled = false) {
    const { draw, line, path } = p, { bounded, point, marks, share, turn, spoke } = round(min, max, x, y), { PI } = Math, cap = r * 0.72;
    const angle = isNumber(value) ? turn(share(value)) : null, spokes = Array.from({ length: 32 }, (_, i) => i / 16 * PI);
    if (bounded && scaled) for (const [every, reach, color, weight] of [[1, 8, "#737a7c", 1.1], [5, 11, ink, 1.8]] as const)
      path(marks.filter(i => i % 5 === 0 === every > 1).map(i => spoke(turn(i / 20), r + 5, r + reach)).join(""), color, weight);
    draw.circle(x, y, r + 2, { fill: linear("#5d6162", "#ffffff") });
    draw.circle(x, y, r, { fill: "#171c1f", shadow: { y: 2.5, blur: 3.5, color: "#101317a8" } });
    draw.circle(x, y - 1, r - 1, { fill: linear("#53595d", "#13191b") });
    path(spokes.map(at => spoke(at + (angle ?? 0), r * 0.79, r - 1.7)).join(""), "#0a101380", 1.4);
    draw.circle(x, y, r * 0.84, { fill: linear("#171b1f", "#53595b") });
    draw.circle(x, y, r * 0.78, { fill: linear("#ffffff", "#757c7e") });
    draw.circle(x, y, cap, { fill: linear("#afb4b5", "#c9cbc8", 157) });
    for (let i = 1; i <= 9; i++) {
      const sectors = [PI / 2, -PI / 2].map(at => {
        const [from, to] = [-1, 1].map(side => gp.point(point(at + side * 0.012 * i * i, cap)));
        return `M${x} ${y}L${from}A${cap} ${cap} 0 0 0 ${to}Z`;
      });
      draw.path(sectors.join(""), { fill: "#ffffff1c" });
    }
    if (angle === null) return;
    if (bounded) line(...point(angle, r * 0.24), ...point(angle, r * 0.74), ink, 3);
    else {
      const dimple = point(angle, r * 0.44);
      draw.circle(...dimple, r * 0.21, { fill: linear("#52585c", "#f8f9f6") });
      draw.circle(...dimple, r * 0.17, { fill: linear("#73797d", "#c5cacb") });
    }
    line(...point(angle, r * 0.81), ...point(angle, r * 0.99), "#ff973e", 3.2);
  }
  function knobFace(value: number | null, span: Span, size = knobSize) {
    const x = size / 2, scaled = size >= 60;
    return face(size, size, p => turning(p, value, span, x, x, scaled ? x - (round(...span).bounded ? 12 : 10) : x - 2, scaled));
  }
  function dialFace(value: number | null, [min, max]: Span, size = knobSize) {
    const x = size / 2, { bounded, point, marks, share, turn, spoke } = round(min, max, x), r = x - 5, path = r - 13;
    return face(size, size, p => {
      p.draw.circle(x, x, r + 2, { fill: linear("#676d6e", "#ffffff") });
      p.draw.circle(x, x, r + 1, { fill: linear("#090f10", "#323c3d") });
      p.draw.circle(x, x, r - 1, { fill: linear("#101c20", "#1b3031"), stroke: "#0c1517" });
      for (const [every, reach, color, weight] of [[1, 8, dim, 1.1], [5, 9.5, low, 1.6]] as const)
        p.path(marks.filter(i => i % 5 === 0 === every > 1).map(i => spoke(turn(i / 20), r - reach, r - 4)).join(""), color, weight);
      if (!isNumber(value)) return p.line(x - 7, x, x + 7, x, dim, 2);
      const at = share(value), angle = turn(at);
      if (bounded && at) p.path(`M${gp.point(point(turn(0), path))}A${path} ${path} 0 ${at > 2 / 3 ? 1 : 0} 1 ${gp.point(point(angle, path))}`, mint, 4);
      p.line(...point(angle, bounded ? r - 9 : 6), ...point(angle, r - 4), mint, 2.6);
    }).locked();
  }
  const knob = (binding: string, value: number | null, [min, max]: Span, rules: Limits) => knobFace(value, [min, max]).cursor("ns-resize").onDrag(press("scrub", { binding, rules: numberRules({ ...rules, min, max }) }));
  function grip([x, y]: Vector2, action?: string | Off, data?: unknown, size: number | Vector2 = 24) {
    const [w, h] = typeof size === "number" ? [size, size] : size;
    const spot = gp.div().absolute().left(x - w / 2).top(y - h / 2).size(w, h).rounded(w === h ? w / 2 : 4)
      .hover(look => look.bg(gp.fade(amber, 0.25)));
    return action === undefined ? spot.cursor("grab") : spot.onDrag(action && ui.action(action, data));
  }

  function gauge({ draw, line }: Tools, x: number, y: number, w: number, h: number, share: number, from = 0) {
    const tall = h > w;
    draw.rect(x, y, w, h, { radius: 3, fill: linear("#101a1e", "#243537"), stroke: "#101718", strokeWidth: 1, shadow: { y: 1, blur: 0.5, color: "#ffffffdc" } });
    for (let i = 0; i <= 10; i++) {
      const long = i % 5 ? 3 : 6, at = 2 + ((tall ? h : w) - 4) * i / 10;
      if (tall) line(x + w - 3 - long, y + at, x + w - 3, y + at, low, 1);
      else line(x + at, y + h - 1 - long, x + at, y + h - 1, low, 1);
    }
    const full = (tall ? h : w) - 4, long = full * Math.abs(share - from);
    const place: Vector4 = tall ? [x + 4, y + 2 + full * (1 - Math.max(share, from)), 7, long] : [x + 2 + full * Math.min(share, from), y + 3, long, 5];
    if (long) draw.rect(...place, { radius: 1.5, fill: mint });
  }

  const hexColor = (value: unknown) => Array.isArray(value) && (value.length === 3 || value.length === 4) && value.every(Number.isFinite)
    ? gp.hex(value.slice(0, 3)) : null;
  const track = { width: 264, height: 44, x: 16, y: 15, w: 176, meter: 34 };
  const fader: Instruments["fader"] = ({ at, text = "—", live = false, off = false, mark, meter, drag }) => {
    const { width, height, x, y, w } = track, wide = 15, tall = 23, color = live ? mint : amber;
    const panel = face(width, height, p => {
      const { draw, line } = p;
      p.well(0, 0, width, height);
      draw.rect(x - 3, y - 2.5, w + 6, 5, { radius: 2.5, fill: "#070c0d" });
      for (const t of [0, 0.25, 0.5, 1, ...(mark ? [mark] : [])]) line(x + w * t, y + 8, x + w * t, y + (t === mark ? 13 : 11), t === mark ? low : dim, t === mark ? 1.6 : 1);
      meter?.(p, track);
      if (at === undefined) return;
      p.text(text, width - 13, height / 2 + 5, off ? low : color, 14, "end");
      const middle = x + w * at;
      if (live) return draw.rect(x - 2, y - 1.5, w * at + 2, 3, { radius: 1.5, fill: mint });
      draw.rect(middle - wide / 2, y - tall / 2, wide, tall, { radius: 3, fill: linear("#fbfaf3", "#a9afaa"), shadow: p.cast(2) });
      draw.rect(middle - 1.2, y - tall / 2 + 2, 2.4, tall - 4, { fill: color });
    });
    return ui.fixed(width, height, at === undefined ? panel : panel.cursor("ew-resize").onDrag(!live && drag));
  };

  const edge = paneEdge, grounds = {
    glass: { cut: well, ink: mint, quiet: low, axes: axisGlow, marks: ["#48605e", low], needle: mint },
    paper: { cut: slip, ink, quiet: legend, axes: axisInk, marks: ["#aca892", "#47463c"], needle: "#d83a26" },
  };
  const inkOf = (value: unknown, live?: boolean) => value == null ? dim : grounds[live ? "glass" : "paper"].ink;
  const within = (left: number, right: number) => ({ position: "Absolute", inset: edges(0), padding: { left: length(left), right: length(right) } });
  function line(value: unknown, { width, height, size, left, right, hint, press, color, quiet, field, wrong, align = "start" }: Row, rows: number): Data {
    const blank = field && !value && !wrong, text = blank ? hint ?? "" : value == null ? "—" : prints.legible(value as string) || "“”", cut = !press || press.type === "device" ? "Truncate" : text.includes("://") ? "TruncateMiddle" : "TruncateStart";
    return {
      text,
      style: {
        ...within(left, width - right), overflow: { x: "Hidden", y: "Hidden" },
        ...rows > 1 && { display: "Flex", flex_direction: "Column", justify_content: "Center" },
        text: { color: blank ? quiet : color, font_size: length(0.9 * size), ...rows > 1 ? { line_height: length(size + 2), line_clamp: rows } : { line_height: length(height), white_space: "Nowrap" }, text_overflow: { [cut]: "…" }, ...align !== "start" && { text_align: align === "end" ? "Right" : "Center" } },
      },
      ...(field && { edit: { ...field, text: value ?? "" } }),
    };
  }
  function figure(value: number | null, { key = "", unit, format, size, room, right, color, quiet, live, field, peers, align = "end" }: Row): Data {
    const print = steady(key, value, { format, unit, size, room, peers, least: live ? 11 : 8, ...(!live && { places: 4 }) }), type = print.size, small = gp.round(Math.min(14, unitShare * type));
    const suffix = {
      text: print.unit,
      style: {
        inset: { top: length(gp.round(0.364 * (type - small))) }, margin: { left: length(unitGap) }, text: { color: quiet, font_size: length(small) },
      },
    };
    return {
      text: print.text,
      style: {
        ...within(right - room, edge), display: "Flex", align_items: "Center", justify_content: { start: "Start", middle: "Center", end: "End" }[align],
        text: { color, font_size: length(type), white_space: "Nowrap", font_features: { tnum: 1 } },
      },
      ...(field && { edit: { ...field, ...typedAs(format, print) } }),
      ...(print.unit && { children: [suffix] }),
    };
  }
  function ruler(draw: Paper, from: number, to: number, middle: number, share: number | null, { marks, needle }: { readonly marks: readonly string[]; readonly needle: string }) {
    const parts = to - from < 90 ? 10 : 20, at = (i: number) => gp.round(from + (to - from) * i / parts), lines = ["", ""];
    for (let i = 0; i <= parts; i++) lines[share !== null && i <= share * parts + 1e-9 ? 1 : 0] += `M${at(i)} ${middle + 6}v-${i % 5 ? 5 : 9}`;
    lines.forEach((d, i) => { if (d) draw.path(d, { stroke: marks[i], strokeWidth: 1.1 }); });
    if (share !== null) draw.line(at(share * parts), middle - 7, at(share * parts), middle + 8, { color: needle, width: 2, round: true });
  }
  function pane(value: unknown, field: Edited | null | undefined, look: PaneLook): Surface {
    const { width = fieldSize.width, size = 15, label = "", sign, span, note, fault, hint, press, wrong } = look;
    const typed = hint !== undefined || wrong && typeof value === "string", shown = value ?? fault ?? note, words = !typed && shown != null && !Number.isFinite(shown), live = !field;
    const ground = grounds[live ? "glass" : "paper"], color = wrong ? wrongInk : value != null || !shown ? look.color ?? inkOf(value, live) : low;
    const tag = Math.min(labelWidth(label), labelRoom(width));
    const left = look.inset ?? (tag ? edge + tag + labelGap : edge), end = width - 80, right = width - (press && field ? 34 : edge);
    const from = left + 2, to = end - 8, ruled = span && to - from >= 40, room = ruled ? right - end : right - left;
    const rows = press?.type === "device" && typeof value === "string" && look.height === undefined ? Math.min(3, Math.ceil(0.9 * size * prints.measure(value) / Math.max(1, room))) : 1;
    const height = look.height ?? (rows > 1 ? (size + 2) * rows + 8 : fieldSize.height), middle = height / 2;
    const { children: layers = [], ...back } = face(width, height, p => {
      const { draw } = p;
      if (!look.bare) ground.cut(draw, 0, 0, width, height);
      if (tag) paintLabel(draw, edge, middle + 0.364 * size, label, { ...ground, space: tag + 4 });
      if (sign) (draw as Drawing).commands.push(...sign);
      if (ruled) ruler(draw, from, to, middle, isNumber(value) ? clamp((value - span[0]) / (span[1] - span[0])) : null, ground);
      if (!words) return;
      if (value == null && fault) p.text(fault, right, middle + 5, red, 13, "end", room);
      else p.value(shown, { ...look, x: right - room, y: middle, width: room, height: 1.3 * size, size, color });
    }).build(width, height);
    const print = { ...look, width, height, size, left, right, room, color, quiet: ground.quiet, live, field };
    const { children: suffix = [], ...text } = words ? {} : typed ? line(value, print, rows) : figure(value as number | null, print);
    const children = [...layers, ...suffix];
    if (press && field) children.push(sideKey(press, height));
    if (ruled && field) {
      const [min, max] = span, whole = look.format === "integer";
      children.push({
        style: {
          position: "Absolute", inset: { left: 100 * from / width + "%", top: length(0), bottom: length(0) },
          size: { width: 100 * (to - from) / width + "%" }, mouse_cursor: "ResizeLeftRight",
        },
        drag: { ...ui.slide(field.binding, { min, max, step: field.rules?.step ?? (whole ? 1 : (max - min) / 100), format: whole ? "integer" : "default" }), path: field.path },
      });
    }
    return { type: "surface", width, height, grow: true, ...(look.unused && { unused: true }), root: { ...back, ...text, children, ...(field === null && { locked: true }) } };
  }
  const ledger: Instruments["ledger"] = (edits, width, height, { strip, rules, paint }) => {
    const touched = "#292e3212", sheet = face(width, height, p => {
      p.slip(0, 0, width, height);
      p.draw.rect(...strip, { fill: paper });
      for (const at of rules) p.line(...at, "#d3cdb8");
      paint(p);
    });
    const whole = gp.div().sizeFull().relative().child(sheet.absolute().inset(0));
    const put = (element: Box, x: number, y: number, w: number, h: number) => whole.child(element.absolute().left(x).top(y).size(w, h));
    const cell: Ledger["cell"] = (box, text, edit, { color = ink, size = 14, side, format } = {}) => put(gp.text(text).paddingX(7).rounded(3).fontSize(size).color(color).truncate()
      .style({ ...(color === odd && { bg: gp.fade(amber, 0.25) }), text: { line_height: length(box[3]), ...(side && { text_align: side }) } })
      .hover(look => look.bg(touched)).edit(edits.binding, { ...edit, action: edits.action, ...format && { format, words: true } }), ...box);
    return {
      whole, put, cell,
      name: (box, name, title, edit, look) => cell(box, name || title, edit, { ...look, color: !name ? "#7b8584" : name === title ? ink : odd }),
      key: (box, press) => put(gp.div().rounded(3).hover(look => look.bg(touched)).onPress(press), ...box),
    };
  };
  const inlay: Instruments["inlay"] = (key, value, look) =>
    new Element(pane(value, { binding: key, path: "", rules: rulesOf(key, {}) }, { ...look, key }).root).size(look.width, look.height);
  function encoder(context: Face, key: string, { value = sample(context, key) as number | null, span, ...rules }: Parameters<Instruments["encoder"]>[2] = {}) {
    const { min, max } = rulesOf(key, rules), ends = span ?? numeric(key)?.span ?? [min, max], held = { ...rules, from: isNumber(value) ? value : undefined };
    return ui.row([
      ui.fixed(knobSize, knobSize, portNamed(context, key)?.connected ? dialFace(value, ends) : knob(key, value, ends, held)),
      ui.number(key, { ...held, label: "", width: 123, height: 43, size: 22 }),
    ]);
  }
  function addInput(input: string): Ported {
    return ui.ports(ui.field(gp.row()), { input });
  }
  function crossKey(press: Press | Sets, width: number, height: number) {
    return face(width, height, ({ cross }) => cross(width / 2, height / 2, legend))
      .size(width, height).rounded(3).hover(look => look.bg("#292e3212")).onPress(press);
  }
  type Ledger = ReturnType<Instruments["ledger"]>;
  return { pane, inkOf, portCap, wrongInk, turning, knobFace, dialFace, instruments: Object.freeze({
    jack, ink, legend, ivory, glass, paper, mint, amber, red, low, dim, grid, odd, axisInk, axisGlow, tint, sample: sample as Instruments["sample"], samples: samples as Instruments["samples"], travel, glow, colorHex: hexColor,
    face, screen, inlay, ledger, mount, numberText, clockText, markText, encoder, addInput, crossKey, ...pushes, sendLamp, fader, faderTravel: track.w, gauge, grip, colorField: colors.field, colorList: colors.list, colorWheel: colors.wheel, colorDial: colors.dial, smallDial: colors.small, opacityFace: colors.opacity, slider: colors.slider, slid: colors.slid, readHex: colors.read, splitColor: colors.split, joinColor: colors.join, moveColor: colors.moved, turnedColor: colors.turned, colorPicker: colors.picker, ...panels, ...reels(), ...pianos(), ...prints,
  } satisfies Instruments) };
})();
