function curves(pathPoint) {
  const rim = 6, scale = 12, edge = rim + scale, inset = edge + 10, boardWidth = 320;
  const paper = Object.freeze({
    width: boardWidth, height: 188, left: inset, time: boardWidth - 2 * inset, zero: 136, unit: 84,
    point: ([time, value]) => [paper.left + paper.time * time, paper.zero - paper.unit * value],
  });

  function wirePath(stretches) {
    const runs = [], first = paper.point(stretches[0].points[0]), last = paper.point(stretches.at(-1).points.at(-1));
    let run = [[edge, first[1]], first];
    for (const { shape, points } of stretches) {
      const [a, b, c, d] = points.map(paper.point);
      if (shape === "hold") {
        runs.push([...run, [d[0], a[1]]]);
        run = [d];
      } else if (shape === "linear") run.push(d);
      else {
        const steps = Math.max(6, Math.ceil((Math.abs(d[0] - a[0]) + Math.abs(d[1] - a[1])) / 5));
        for (let i = 1; i <= steps; i++) {
          const s = i / steps, r = 1 - s;
          run.push([0, 1].map(k => r * r * r * a[k] + 3 * r * r * s * b[k] + 3 * r * s * s * c[k] + s * s * s * d[k]));
        }
      }
    }
    return [...runs, [...run, [paper.width - edge, last[1]]]];
  }

  function nearest(stretches, [x, y]) {
    let best = { distance: Infinity };
    for (const run of wirePath(stretches)) for (let i = 1; i < run.length; i++) {
      const [a, b] = run[i - 1], [c, d] = run[i], length = (c - a) ** 2 + (d - b) ** 2;
      const s = length && Math.max(0, Math.min(1, ((x - a) * (c - a) + (y - b) * (d - b)) / length));
      const point = [a + s * (c - a), b + s * (d - b)], distance = Math.hypot(point[0] - x, point[1] - y);
      if (distance < best.distance) best = { distance, time: (point[0] - paper.left) / paper.time };
    }
    return best;
  }

  const lcd = "#c3d1a5", ink = "#182f2c", frame = "#303b3d";

  function wireBoard({ keys, selected, stretch, stretches, arms, position, value }, action, rightPress) {
    const { face } = instruments;
    const { width, height, left, zero, unit, point } = paper, right = left + paper.time;
    const pins = keys.map(({ at, value }) => point([at, value]));
    const print = face(width, height, ({ draw, path, text }) => {
      draw.rect(0, 0, width, height, { fill: frame });
      draw.rect(rim - 1, 0, width - 2 * rim + 2, height, { fill: "#1b2525" });
      draw.rect(rim, 0, width - 2 * rim, height, { fill: lcd });
      let grid = "", ticks = "";
      for (let i = 0; i <= 20; i++) {
        const x = left + paper.time * i / 20;
        for (let j = -5; j <= 15; j++) {
          const y = zero - unit * j / 10;
          grid += `M${pathPoint(x, y)}h0.4`;
          if (i === 0) ticks += `M${pathPoint(left - 2, y)}h4`;
        }
        const r = i % 5 ? 2 : 4;
        ticks += `M${x} ${zero - r}v${2 * r}`;
      }
      path(grid, "#536c5b88", 1);
      path(ticks, "#526656", 1);
      path(`M${left} 1V${height - 1}M${edge} ${zero}H${width - edge}`, "#415948", 1.2);
      path(`M${left} ${zero - unit}H${right}V${zero}`, "#60735d88", 0.9);
      const label = rim + scale / 2;
      text(label, zero - 6, "0", ink, 11);
      text(label, zero - unit - 6, "1", ink, 11);
      text(width - label, zero + 16, "1", ink, 11);
    });
    const wire = face(width, height, ({ draw, path }) => {
      const [start, end] = [pins[stretch][0], pins[stretch + 1][0]];
      draw.rect(start, height - 4, end - start, 3, { fill: ink });
      let trace = `M${edge} ${pins[0][1]}L${pathPoint(...pins[0])}`, steps = "";
      for (const { shape, points } of stretches) {
        const [a, b, c, d] = points.map(point);
        if (shape === "hold") {
          trace += `L${pathPoint(d[0], a[1])}M${pathPoint(...d)}`;
          for (let y = Math.min(a[1], d[1]) + 4; y < Math.max(a[1], d[1]) - 3; y += 5)
            steps += `M${pathPoint(d[0], y)}v1.5`;
        } else trace += shape === "linear" ? "L" + pathPoint(...d)
          : `C${pathPoint(...b)} ${pathPoint(...c)} ${pathPoint(...d)}`;
      }
      if (steps) path(steps, "#455e4f", 1.3);
      for (const { from, to } of arms) path("M" + point(from) + "L" + point(to), "#53695a", 1.4);
      path(trace + "H" + (width - edge), ink, 2.6);
      if (Number.isFinite(position)) path(`M${hair(position)} 0V${height}`, "#a13729", 1.2);
    });
    const works = face(width, height, ({ draw }) => {
      for (const { to } of arms) {
        const [x, y] = point(to);
        draw.rect(x - 4, y - 4, 8, 8, { fill: lcd, stroke: ink, strokeWidth: 1.6 });
      }
      pins.forEach(([x, y], i) => {
        if (i === selected) draw.circle(x, y, 9, { fill: lcd, stroke: ink, strokeWidth: 2 });
        draw.circle(x, y, 5.7, { fill: ink, stroke: lcd, strokeWidth: 1 });
      });
      if (Number.isFinite(position) && Number.isFinite(value)) {
        const [x, y] = [hair(position), point([0, value])[1]];
        draw.circle(x, y, 4.8, { fill: "#6d1509" });
        draw.circle(x, y, 3.8, { fill: "#de492e" });
      }
    });

    const spot = ([x, y], r, cursor, color) => gp.div().absolute().left(x - r).top(y - r).size(2 * r).rounded(r)
      .cursor(cursor).hover({ bg: color });
    const board = gp.div().sizeFull().relative().cursor("Arrow").onDrag(action)
      .child(print).child(gp.div().absolute().inset(0).child(wire));
    if (rightPress) board.onRightPress(rightPress);
    for (const at of beads(stretches)) board.child(spot(at, 6, "DragCopy", "#20282b70"));
    board.child(gp.div().absolute().inset(0).child(works));
    for (const { to } of arms) board.child(spot(point(to), 9, "grab", "#24463838"));
    for (const at of pins) board.child(spot(at, 11, "grab", "#24463838"));
    return ui.fixed(width, height, board);
  }

  const hair = position => Math.max(edge + 5, Math.min(paper.width - edge - 5, paper.left + paper.time * position));
  function beads(stretches) {
    const places = [], pitch = 9;
    for (const run of wirePath(stretches)) {
      let left = pitch / 2;
      for (let i = 1; i < run.length; i++) {
        const [a, b] = run[i - 1], [c, d] = run[i], length = Math.hypot(c - a, d - b);
        for (; left <= length; left += pitch) places.push([a + (c - a) * left / length, b + (d - b) * left / length]);
        left -= length;
      }
    }
    return places;
  }

  function passage([input, from, incoming], [output, to, outgoing], { width = paper.width } = {}) {
    const height = 36, mid = width / 2;
    const window = instruments.face(width, height, p => {
      const { draw, text } = p;
      draw.rect(0, 0, width, height, { radius: 7, fill: gp.linear("#596366", frame) });
      draw.rect(0, 7, width, height - 7, { fill: frame });
      draw.rect(rim - 1, rim - 1, width - 2 * rim + 2, height - rim + 1, { fill: "#1b2525" });
      draw.rect(rim, rim, width - 2 * rim, height - rim, { fill: gp.linear("#90a07f", lcd) });
      draw.rect(rim, height - 1, width - 2 * rim, 1, { fill: ink });
      text(14, 25, from, ink, 12, "start");
      text(width - 14, 25, to, ink, 12, "end");
      p.path(`M${mid - 6} 21h12m-5 -5l5 5l-5 5`, ink, 1.5);
      const figure = { y: 21, width: mid - 85, size: 16, color: ink };
      p.number(incoming, { ...figure, x: 65 });
      p.number(outgoing, { ...figure, x: mid + 19 });
    });
    return ui.ports(ui.fixed(width, height, window), { input, output, at: 21 / height });
  }

  function coordinates(context, horizontal, vertical, nextPoint) {
    const height = 38, badge = 66, width = (paper.width - badge) / 2;
    const { selected } = context.config;
    function base({ draw, width }, left, right) {
      const x = left ? rim : 0, w = width - x - (right ? rim : 0);
      draw.rect(0, 0, width, height, { radius: 6, fill: frame });
      draw.rect(0, 0, width, height - 7, { fill: frame });
      draw.rect(x, height - 8, w, 8, { fill: frame });
      draw.rect(x, 0, w, height - rim, { fill: lcd });
      draw.rect(x, 0, w, 1, { fill: ink });
    }
    const index = instruments.face(badge, height, p => {
      base(p, true, false);
      p.draw.rect(12, 6, 52, 21, { radius: 2, fill: ink });
      p.text(38, 21, "P" + String(selected + 1).padStart(2, "0"), lcd, 13, "middle", 48);
    });
    index.cursor("pointer").onPress(nextPoint);
    const field = (axis, [name, min, max]) => instruments.numberFace(context, "keys",
      { width, height, path: [selected, name], min, max, step: 0.01, inlineEntry: true }, (p, { value, entry }) => {
        base(p, false, axis === "Y");
        p.text(20, 22, axis + "=", ink, 15, "start");
        const digits = { x: 43, y: 16, width: 48, slots: 5, size: 16, color: ink };
        if (!entry) return p.number(value, digits);
        const cells = numberCells(entry.text);
        digits.width = Math.min(68, Math.max(digits.width, cells * digits.size / 1.68));
        p.number(value, { ...digits, entry, entryDigits: 9, markY: 26 });
      });
    return ui.row([ui.fixed(badge, height, index), field("X", horizontal), field("Y", vertical)], { gap: "joined" });
  }

  function graduations(a, b, span, margin, emit) {
    if (!Number.isFinite(a) || !Number.isFinite(b) || a === b) return;
    const distance = b - a;
    if (!Number.isFinite(distance)) return graduations(a / 10, b / 10, span, margin, emit);
    const exponent = Math.ceil(Math.log10(Math.abs(distance)) - Math.log10(span * 5 / 2));
    const unit = Math.max(Number.MIN_VALUE, 10 ** exponent);
    const pixels = unit / distance * span;
    const phase = (a % (100 * unit)) / unit;
    const end = phase + span / pixels, extra = margin / Math.abs(pixels);
    const first = Math.ceil(Math.min(phase, end) - extra), last = Math.floor(Math.max(phase, end) + extra);
    for (let n = first; n <= last; n++) {
      const offset = (n - phase) * pixels;
      const multiple = n % 100 === 0 ? 100 : n % 50 === 0 ? 50 : n % 10 === 0 ? 10 : n % 5 === 0 ? 5 : 1;
      const spacing = Math.abs(pixels) * multiple;
      const length = Math.min(34, 12 + 10 * Math.log2(spacing / 4));
      const clearance = Math.min(Math.abs(offset), Math.abs(span - offset));
      const visible = length * Math.min(1, Math.max(0, (clearance - 1.5) / 2));
      if (visible > 2) emit(offset, visible);
    }
  }

  function rangePanel(context, { first, last, stops }, { value, result, part, fault }) {
    const { face, ink, low, numberFace } = instruments;
    const width = 212, field = 112, band = 44, caption = 36, height = 36;
    const total = 2 * band + caption, span = total - band, start = band / 2;
    const frame = "#30393c", paper = "#f4efdb", mark = "#47463c";

    function reading(label, n, error) {
      return ui.fixed(width, height, face(width, height, p => {
        p.well(0, 0, width, height);
        p.text(12, height / 2 + 4.5, label, low, 13, "start");
        if (error) p.text(width - 12, height / 2 + 5, error, low, 14, "end", width - 54);
        else p.number(n, { x: 44, width: width - 56, size: 19, digits: 10 });
      }));
    }

    function backing({ draw, width, height }, top, bottom, right = false) {
      const left = right ? 0 : 3, y = top ? 3 : 0, w = width - 3;
      draw.rect(0, 0, width, height, { fill: frame });
      draw.rect(left, y, w, height - y - (bottom ? 3 : 0), { fill: paper });
      if (top) draw.rect(left, 3, w, 7, { fill: gp.linear("#342a1640", "#342a1600") });
      if (bottom) draw.rect(left, height - 4, w, 1, { fill: "#fffdf7" });
    }

    function endpoint(key, top, bottom) {
      const control = numberFace(context, key, { width: field, height: band, inlineEntry: true },
        (p, { value, connected, entry, text }) => {
          backing(p, top, bottom);
          const y = band / 2, room = field - 26;
          p.draw.rect(10, y - 13, field - 16, 26, {
            radius: 3, fill: connected ? "#d2dad3" : "#fffdf2", stroke: entry ? "#b74928" : "#bcb69f",
          });
          p.number(value, { token: text, entry, entryDigits: 12, align: "center", width: room, x: 15, y,
            size: 16, slots: 1, color: connected ? "#126056" : ink });
        });
      return ui.ports(control, { input: key });
    }

    const fields = [
      endpoint(first, true, false),
      ui.fixed(field, caption, face(field, caption, p => {
        backing(p, false, false);
        p.text(field / 2 + 2, caption / 2 + 4.5, stops ? "Limits" : "Range", mark, 13);
      })),
      endpoint(last, false, true),
    ];

    const track = face(width - field, total, p => {
      const { draw, line, path } = p;
      const rail = p.width - (stops ? 26 : 44), edge = rail - 17, half = 7;
      backing(p, true, true, true);
      for (const input of [0, 1]) {
        const y = start + input * span;
        line(2, y, edge, y, mark, 1.6);
        if (!stops) {
          path(`M${rail + 16} ${y}l6 -3.5v7Z`, mark, 0.5, mark);
          p.text(rail + 32, y + 5, String(input), mark, 14);
        }
      }
      let ticks = "", margin = "";
      const a = instruments.sample(context, first), b = instruments.sample(context, last);
      graduations(a, b, span, stops ? 0 : 12, (offset, length) => {
        const tick = `M${pathPoint(edge, start + offset)}h-${length.toFixed(2)}`;
        if (offset < 0 || offset > span) margin += tick;
        else ticks += tick;
      });
      if (ticks) path(ticks, mark, 1);
      if (margin) path(margin, "#aca892", 1);
      p.opening(rail - 14, 4, 28, total - 8);
      p.rod(rail, 9, rail, total - 9, 5, "steel", { shadow: false });
      if (stops) {
        for (const side of [-1, 1]) {
          const y = total / 2 + side * (span / 2 + half + 5);
          draw.rect(rail - 12, y - 5, 24, 10, { radius: 2, fill: gp.linear("#fffef7", "#909da1") });
          p.screw(rail, y, 3.5);
        }
      }
      if (!Number.isFinite(part)) return;
      const y = start + Math.max(-12, Math.min(span + 12, part * span));
      draw.rect(rail - 12, y - half, 24, 2 * half, {
        radius: 2, fill: gp.linear("#526265", "#111c20"), stroke: "#101a1c",
      });
      line(rail - 11, y, rail + 11, y, "#ff5138", 2);
      path(`M${rail - 12} ${y - 5}v10L${edge - 9} ${y}Z`, "#a42318", 0.6, "#ed432c");
    });
    return ui.column([
      ui.ports(reading("In", value), { input: "value" }),
      ui.row([ui.column(fields, { gap: "joined" }), ui.fixed(width - field, total, track)], { gap: "joined" }),
      ui.ports(reading("Out", result, fault), { output: "value" }),
    ], { gap: 8 });
  }

  function slideRule(context, reading) {
    return rangePanel(context, { first: "toLow", last: "toHigh", stops: false }, reading);
  }

  function limiter(context) {
    const value = instruments.sample(context, "value"), result = context.output("value");
    const a = instruments.sample(context, "min"), b = instruments.sample(context, "max");
    const k = Number.isFinite(b - a) ? 1 : 0.5;
    const part = result == null ? null : a === b ? 0.5 : (result * k - a * k) / (b * k - a * k);
    return rangePanel(context, { first: "min", last: "max", stops: true }, { value, result, part });
  }

  return { paper, wireBoard, nearest, passage, coordinates, slideRule, limiter };
}
