type Metal = "steel" | "brass";
interface Figure { readonly key?: string; readonly x?: number; readonly y?: number; readonly width?: number; readonly size?: number; readonly color?: string; readonly digits?: number }
interface Tools extends Size {
  readonly draw: Paper;
  text(words: string | number, x: number, y: number, color?: string, size?: number, align?: Align, room?: number, bold?: boolean): void;
  note(words: string | Off, options?: { readonly x?: number; readonly y?: number; readonly room?: number; readonly color?: string }): void;
  number(value: number | null, options?: Figure & { readonly format?: Limits["format"]; readonly unit?: string; readonly label?: string; readonly align?: Align; readonly peers?: readonly number[]; readonly clocks?: boolean }): void;
  value(value: unknown, options: Figure & { readonly x: number; readonly y: number; readonly width: number; readonly height?: number; readonly shape?: Kind }): void;
  picture(picture: PictureSource, x: number, y: number, width: number, height: number, look?: { readonly align?: Align; readonly opacity?: number; readonly backed?: boolean }): void;
  swatch(color: Color, x: number, y: number, width: number, height: number, look?: { readonly opacity?: number; readonly shadow?: Shadow }): void;
  wave(sound: Sound, x: number, y: number, width: number, height: number, color: string, fault?: string, line?: boolean): void;
  path(d: string, color: string, width?: number, fill?: string): void;
  line(x1: number, y1: number, x2: number, y2: number, color: string, width?: number): void;
  cross(x: number, y: number, color: string, r?: number): void;
  head(x: number, y: number, angle: number, color: string): void;
  ways(x: number, y: number, r: number, color: string): void;
  lamp(value: unknown, x: number, y: number, radius?: number, color?: string): void;
  well(x: number, y: number, width: number, height: number, radius?: number): void;
  slip(x: number, y: number, width: number, height: number, radius?: number): void;
  opening(x: number, y: number, width: number, height: number, look?: { readonly radius?: number; readonly fill?: Paint }): void;
  cast(lift: number): Shadow;
  rod(x1: number, y1: number, x2: number, y2: number, width: number, metal?: Metal): void;
  wire(d: string, width: number, metal?: Metal): void;
  disc(x: number, y: number, r: number, metal?: Metal, look?: { readonly shadow?: boolean }): void;
  screw(x: number, y: number, r?: number): void;
  handle(x: number, y: number, width: number, height: number, radius: number, color?: string): void;
  trace(d: string): void;
  mark(x: number, y: number, width: number, height: number): void;
}

interface PaneLook extends Pane, Digits {
  readonly key?: string; readonly sign?: readonly Command[]; readonly span?: Vector2; readonly note?: string; readonly fault?: string | null; readonly hint?: string; readonly press?: Press; readonly format?: string;
  readonly peers?: Numbers; readonly shape?: Kind; readonly wrong?: boolean; readonly bare?: boolean; readonly color?: string; readonly align?: Align;
}
interface Row extends Omit<PaneLook, "color"> {
  readonly width: number; readonly height: number; readonly size: number; readonly left: number; readonly right: number; readonly room: number; readonly color: string; readonly quiet: string;
  readonly live: boolean; readonly field?: Edited | null;
}
const knobSize = 82;
const { instruments, pane, inkOf, portCap, wrongInk, turning, bearing, meter, knobFace, meterFace } = (() => {
  const { on, ...prints } = goods(), { waits, ...panels } = pictures(), { sideKey } = pushKeys(), { ink, legend, ivory, glass, mint, amber, red } = host, paper = "#f1ecdb", odd = "#b04e00", wrongInk = "#b92a1a";
  const low = "#b1c4c4", dim = "#597074";
  type Axes = readonly [string, string, string];
  const axisInk: Axes = ["#a53527", "#17623a", "#19538e"], axisGlow: Axes = ["#ff7a66", "#5fdc92", "#6fb4ff"];
  const linear = gp.linear;
  const clamp = (n: number) => Math.max(0, Math.min(1, n));
  const travel = (key: string, target: number, ms = 300, state: unknown = target) => {
    if (!Number.isFinite(target) || !Number.isFinite(ms) || ms < 0)
      throw RangeError("Expected a finite position and nonnegative travel time");
    const frame = current().motion;
    if (!frame || frame.still) return target;
    const tracks = frame.tracks ??= new Map();
    key = ownName(frame, "travel:" + key);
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
  const cabled = (names: string, driven: boolean) => {
    const key = "cabled:" + names, share = travel(key, driven ? 1 : 0);
    current().motion?.asked?.delete("travel:" + key);
    return share;
  };
  const loose = (names: readonly string[]) => {
    const ports = portsIn(names);
    return ports.length ? 1 - cabled(ports.join(), ports.every(currentCard().wired)) : 1;
  };
  function swapped(names: string, driven: boolean, free: () => Element, shown: () => Element): Element {
    const share = cabled(names, driven), layer = (face: Element, opacity: number) => face.absolute().inset(0).opacity(opacity);
    return !share ? free() : share === 1 ? shown() : gp.div().relative().sizeFull().child(layer(free(), 1 - share)).child(layer(shown(), share));
  }

  const tint = (color: string, fraction: number) => gp.blend(color, fraction < 0 ? "#000000" : "#ffffff", Math.abs(fraction));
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
    const note: Tools["note"] = (words, { x = width / 2, y = height / 2, room = width - 16, color } = {}) => {
      if (!words || words === "—" && x === width / 2 && waits(p, y, room, color ?? low)) return;
      text(words, x, y + 4.5, color ?? (words === "—" ? dim : low), 13, "middle", room);
    };
    const path: Tools["path"] = (d, stroke, strokeWidth = 2, fill) => draw.path(d, {
      stroke, strokeWidth, round: true, ...(fill ? { fill } : {}),
    });
    const line: Tools["line"] = (x1, y1, x2, y2, color, width = 1) => draw.line(x1, y1, x2, y2, { color, width, round: true });
    const cross: Tools["cross"] = (x, y, color, r = 3) => path(`M${x - r} ${y - r}l${2 * r} ${2 * r}M${x + r} ${y - r}l${-2 * r} ${2 * r}`, color, 1.6);
    const head: Tools["head"] = (x, y, angle, color) => {
      const [c, s] = [Math.cos(angle), Math.sin(angle)], at = (along: number, out: number) => `${(x + along * c - out * s).toFixed(2)} ${(y + along * s + out * c).toFixed(2)}`;
      const shape = `M${at(0, -3.6)}L${at(5, 0)}L${at(0, 3.6)}Z`;
      path(shape, "#0b1013b0", 2.4);
      draw.path(shape, { fill: color });
    };
    const ways: Tools["ways"] = (x, y, r, color) => [1, -1].forEach(side => head(x + side * (r + 2.5), y, side > 0 ? 0 : Math.PI, color));
    const tools = {
      draw, width, height, text, note, path, line, cross, head, ways,
      number: (value: number | null, options?: Parameters<Tools["number"]>[1]) => paintNumber({ draw, width, height }, value, options),
      lamp: (...args: Parameters<Tools["lamp"]>) => lamp(draw, ...args),
      well: (...args: Parameters<Tools["well"]>) => well(draw, ...args),
      slip: (...args: Parameters<Tools["slip"]>) => slip(draw, ...args),
      ...materials({ draw, path, line }),
    };
    const p: Tools = { ...tools, ...on(tools) };
    return p;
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
  function turning(p: Tools, value: unknown, [min, max]: Span, x: number, y: number, size: number) {
    const { draw, line, path } = p, { bounded, point, marks, share, turn, spoke } = round(min, max, x, y), { PI } = Math;
    const scaled = size >= 60, r = size / 2 - (scaled ? bounded ? 12 : 10 : 2), cap = r * 0.72;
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
  function bearing(value: unknown, [min, max]: Span) {
    const { bounded, share } = round(min, max);
    return isNumber(value) ? share(value) * (bounded ? 270 : 360) : 0;
  }
  function knobFace(value: number | null, span: Span, size = knobSize) {
    const knob = face(size, size, p => turning(p, value, span, size / 2, size / 2, size));
    knob.data.turn = bearing(value, span);
    return knob;
  }
  function dialAt([min, max]: Span, x: number, y: number, size: number) {
    const { bounded, marks, share } = round(min, max), long = size / 2, foot = bounded ? y + 0.27 * size : y, { PI } = Math;
    const spoke = (at: number, from: number, to: number) => {
      const angle = PI * (bounded ? 0.8 - 0.6 * at : 0.5 - 2 * at), [c, s] = [Math.cos(angle), Math.sin(angle)];
      return gp.trail([[x + from * c, foot - from * s], [x + to * c, foot - to * s]]);
    };
    const rim = bounded ? 1.06 * long : long - 7;
    const needle = (value: number) => spoke(share(value), bounded ? 0.16 * size : 0, rim);
    function draw(p: Tools, value: unknown) {
      if (bounded) p.well(x - long, y - 0.36 * size, size, 0.72 * size);
      else p.well(x - long, y - long, size, size);
      for (const [every, reach, color, weight] of [[1, 0.08, dim, 1.1], [5, 0.15, low, 1.6]] as const)
        p.path(marks.filter(i => i % 5 === 0 === every > 1).map(i => spoke(i / 20, rim - reach * size, rim)).join(""), color, weight);
      if (isNumber(value)) p.path(needle(value), mint, 1.6);
      else p.line(x - 7, y, x + 7, y, dim, 2);
    }
    return { draw, needle };
  }
  function meter(p: Tools, value: unknown, span: Span, x: number, y: number, size: number) {
    dialAt(span, x, y, size).draw(p, value);
  }
  function meterFace(value: number | null, span: Span, size = knobSize) {
    const dial = dialAt(span, size / 2, size / 2, size);
    const paint: Repaint = (before, value) => {
      const canvas = before.canvas!, last = canvas.commands.at(-1)!, d = dial.needle(value);
      if (last.d === d) return before;
      return { ...before, canvas: { ...canvas, commands: canvas.commands.with(-1, { ...last, d }) } };
    };
    return { root: face(size, size, p => dial.draw(p, value)), paint };
  }
  function gauge({ draw, line }: Tools, x: number, y: number, w: number, h: number, share: number | null, from = 0) {
    const tall = h > w;
    draw.rect(x, y, w, h, { radius: 3, fill: linear("#101a1e", "#243537"), stroke: "#101718", strokeWidth: 1, shadow: { y: 1, blur: 0.5, color: "#ffffffdc" } });
    for (let i = 0; i <= 10; i++) {
      const long = i % 5 ? 4 : 7, at = 2 + ((tall ? h : w) - 4) * i / 10;
      if (tall) line(x + w - 3 - long, y + at, x + w - 3, y + at, i % 5 ? dim : low, 1);
      else line(x + at, y + h - 2 - long, x + at, y + h - 2, i % 5 ? dim : low, 1);
    }
    if (share === null) return;
    const full = (tall ? h : w) - 6, [end, start] = [share, from].map(n => 3 + full * (tall ? 1 - n : n));
    if (tall) line(x + 6, y + start, x + 6, y + end, mint, 2.4);
    else line(x + start, y + 5, x + end, y + 5, mint, 2.4);
  }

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
  function figure(value: number | null, row: Row, bind?: (paint: Repaint) => void): Data {
    const { key = "", unit, format, size, room, live, peers } = row;
    const options = { format, unit, size, room, peers, least: live ? 11 : 8, ...(!live && { places: 4 }) };
    const slot = numberSlot(key), print = steady(slot, value, options);
    bind?.((before, next) => {
      const fresh = steady(slot, next, options);
      if ((before.style!.text as Style).font_size === length(fresh.size) && (before.children?.[0]?.text ?? "") === fresh.unit)
        return fresh.text === before.text ? before : { ...before, text: fresh.text };
      const digits = digitsOf(fresh, row);
      return { ...before, ...digits, children: digits.children ?? [] };
    });
    return digitsOf(print, row);
  }
  function digitsOf(print: ReturnType<typeof steady>, { format, room, right, color, quiet, field, align = "end" }: Row): Data {
    const type = print.size, small = gp.round(Math.min(14, unitShare * type));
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
  const backgrounds = kept<string, Data>(512);
  function pane(value: unknown, field: Edited | null | undefined, look: PaneLook, bind?: (paint: Repaint) => void): Surface {
    const { width = fieldSize.width, size = 15, label = "", sign, span, note, fault, hint, press, wrong } = look;
    const typed = hint !== undefined || wrong && typeof value === "string", shown = value ?? fault ?? note, words = !typed && shown != null && !Number.isFinite(shown), live = !field;
    const ground = grounds[live ? "glass" : "paper"], color = wrong ? wrongInk : value != null || !shown ? look.color ?? inkOf(value, live) : low;
    const tag = Math.min(labelWidth(label), labelRoom(width));
    const left = look.inset ?? (tag ? edge + tag + labelGap : edge), end = width - 80, right = width - (press && field ? 34 : edge);
    const from = left + 2, to = end - 8, ruled = span && to - from >= 40, room = ruled ? right - end : right - left;
    const rows = press?.type === "device" && typeof value === "string" && look.height === undefined ? Math.min(3, Math.ceil(0.9 * size * prints.measure(value) / Math.max(1, room))) : 1;
    const height = look.height ?? (rows > 1 ? (size + 2) * rows + 8 : fieldSize.height), middle = height / 2;
    const key = !words && !sign && !ruled ? JSON.stringify([width, height, size, label, live, !!look.bare]) : undefined;
    const drawPane = () => face(width, height, p => {
      const { draw } = p;
      if (!look.bare) ground.cut(draw, 0, 0, width, height);
      if (tag) paintLabel(draw, edge, middle + 0.364 * size, label, { ...ground, space: tag + 4 });
      if (sign) (draw as Drawing).commands.push(...sign);
      if (ruled) ruler(draw, from, to, middle, isNumber(value) ? clamp((value - span[0]) / (span[1] - span[0])) : null, ground);
      if (!words) return;
      if (value == null && fault) p.text(fault, right, middle + 5, red, 13, "end", room);
      else p.value(shown, { ...look, x: right - room, y: middle, width: room, height: 1.3 * size, size, color });
    }).build(width, height, 0, key ? "" : undefined);
    const { children: layers = [], ...back } = key ? backgrounds(key, () => {
      const made = drawPane();
      return { ...made, canvas: currentCard().still(made.canvas!) };
    }) : drawPane();
    const print = { ...look, width, height, size, left, right, room, color, quiet: ground.quiet, live, field };
    const { children: suffix = [], ...text } = words ? {} : typed ? line(value, print, rows) : figure(value as number | null, print, ruled || layers.length ? undefined : bind);
    const children = [...layers, ...suffix];
    if (press && field) children.push(sideKey(press, height));
    if (ruled && field) {
      const [min, max] = span;
      children.push({
        style: {
          position: "Absolute", inset: { left: 100 * from / width + "%", top: length(0), bottom: length(0) },
          size: { width: 100 * (to - from) / width + "%" }, mouse_cursor: "ResizeLeftRight",
        },
        drag: { type: "slide", binding: field.binding, rules: rulesOf(field.binding, { min, max, step: field.rules?.step ?? (max - min) / 100, format: "default" }), path: field.path },
      });
    }
    return { width, height, root: { ...back, ...text, children, ...(field === null && { locked: true }) } };
  }
  function crossKey(press: Press | Sets, width: number, height: number) {
    return face(width, height, ({ cross }) => cross(width / 2, height / 2, legend))
      .size(width, height).rounded(3).hover(look => look.bg("#292e3212")).onPress(press);
  }
  return { pane, inkOf, portCap, wrongInk, turning, bearing, meter, knobFace, meterFace, instruments: Object.freeze({
    ink, legend, ivory, glass, paper, mint, amber, red, low, dim, odd, axisInk, axisGlow, tint, travel, glow,
    cabled, loose, swapped, face, tools, numberText, crossKey, gauge, ...panels, ...prints,
  }) };
})();
