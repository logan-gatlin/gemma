const colors = (() => {
  const sized = (side, rim) => ({ side, rim, disc: side - 2 * rim }), large = sized(188, 16), small = sized(112, 9), { rim, disc, side } = large, strip = 55, gap = 9, width = side + gap + strip, bar = 36, faint = 1e-6, slot = 7, knob = 9.5;
  const { linear } = gp, { min, max, hypot, PI } = Math, unit = n => max(0, min(1, n));

  function split([r, g, b]) {
    const value = max(r, g, b), range = value - min(r, g, b);
    if (!range) return { hue: 0, saturation: 0, value };
    const sector = value === r ? (g - b) / range : value === g ? 2 + (b - r) / range : 4 + (r - g) / range;
    return { hue: (sector + 6) % 6 / 6, saturation: range / value, value };
  }
  const join = ({ hue, saturation, value }) => [5, 3, 1].map(offset => {
    const k = (hue * 6 + offset) % 6;
    return value * (1 - saturation * unit(min(k, 4 - k)));
  });
  const under = (x, y, value) => ({ hue: (Math.atan2(-y, x) / (2 * PI) + 1) % 1, saturation: min(1, hypot(x, y)), value });

  function hex(color) {
    return color ? gp.hex(color).toUpperCase() : "—";
  }
  function read(text) {
    const digits = text.trim().replace(/^#/, "");
    if (!/^([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) throw "Enter a color such as #F80 or #FF8800.";
    const size = digits.length < 6 ? 1 : 2;
    return digits.match(RegExp(`.{${size}}`, "g")).map(part => parseInt(part.repeat(3 - size), 16) / 255);
  }
  const typed = (text, held, clears) => {
    if (clears && !text.trim()) return null;
    const color = read(text);
    return [...color, ...(held ?? []).slice(color.length)];
  };

  const spotOf = ({ hue, saturation }, { side, disc }) => [Math.cos(2 * PI * hue), -Math.sin(2 * PI * hue)].map(n => (side + n * saturation * disc) / 2);
  function moved(held, { from, taken, settled }, part, way, size = large) {
    const { side, disc } = size, { hue, saturation, value } = held ?? { hue: 0, saturation: 0, value: 1 };
    if (part === "value") {
      const at = taken([from.x, rim + disc * (1 - value)], held ? 13 : -1);
      return at && { hue, saturation, value: unit(settled(1 - (at[1] - rim) / disc, 1 / disc)) };
    }
    const at = hypot(from.x - side / 2, from.y - side / 2) > side / 2 ? null : taken(spotOf({ hue, saturation }, size), held ? knob : -1);
    if (!at) return null;
    const spot = under(...at.map(n => (2 * n - side) / disc), value > faint ? value : 1);
    const share = unit(settled(spot.saturation * (way === undefined ? 1 : Math.cos(2 * PI * (spot.hue - way))), 2 / disc, [0]));
    return { ...spot, hue: share ? spot.hue : hue, saturation: share };
  }
  function turned(begun, event, part) {
    const color = begun ?? [1, 1, 1];
    if (part === "opacity") {
      const share = slide(event, color[3] ?? 1);
      return share === null ? null : [...color.slice(0, 3), share];
    }
    const next = moved(begun && split(begun), event, part);
    return next && [...join({ ...next, value: max(faint, next.value) }), ...color.slice(3)];
  }
  function turn(event) {
    const { config, start, data: { binding, path, part } } = event, color = turned(valueAt(start[binding], path), event, part);
    return color ? { [binding]: replaceAt(config[binding], path, color) } : {};
  }

  const dials = new Map();
  function rainbow(size) {
    if (dials.has(size)) return dials.get(size);
    const { side, rim, disc } = size, tick = rim / 16, radius = disc / 2, half = side / 2, wedges = [], marks = [];
    for (let i = 0; i < 360; i++) {
      const [from, to] = [i - 0.5, i + 2].map(degrees => degrees * PI / 180), at = angle => `${Math.cos(angle).toFixed(6)} ${Math.sin(angle).toFixed(6)}`;
      const middle = i * PI / 180;
      wedges.push(`<path fill="${gp.hex(join(under(Math.cos(middle), Math.sin(middle), 1)))}" d="M0 0L${at(from)}L${at(to)}Z" transform="scale(${half})"/>`);
    }
    for (let i = 0; i < 24; i++)
      marks.push(`<path d="M${radius + 6 * tick} 0h${(i % 4 ? 3 : 6) * tick}" stroke="${i % 4 ? "#868e8f" : "#d9deda"}" stroke-width="1.3" transform="rotate(${15 * i})"/>`);
    dials.set(size, gp.svg(`<svg viewBox="${-half} ${-half} ${side} ${side}"><defs>
      <clipPath id="rim"><circle r="${radius}"/></clipPath>
      <radialGradient id="saturation"><stop stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>
      <linearGradient id="wall" x2="0%" y2="100%"><stop stop-color="#020608" stop-opacity=".8"/>
        <stop offset=".54" stop-color="#0c1419" stop-opacity=".28"/><stop offset="1" stop-color="#fff" stop-opacity=".38"/></linearGradient>
      </defs><g clip-path="url(#rim)" shape-rendering="crispEdges">${wedges.join("")}</g><circle r="${radius}" fill="url(#saturation)"/>
      <g clip-path="url(#rim)" fill="none" stroke="url(#wall)">
        <circle r="${radius}" stroke-width="5.4" opacity=".4"/><circle r="${radius}" stroke-width="3.8" opacity=".66"/><circle r="${radius}" stroke-width="2"/>
        <path d="M-.855 -.467A.974 .974 0 0 1 .109 -.968" transform="scale(${radius})" stroke="#fff" stroke-opacity=".72" stroke-width=".016" stroke-linecap="round"/>
      </g>${marks.join("")}</svg>`, { width: 1.5 * side, height: 1.5 * side }).absolute().inset(0));
    return dials.get(size);
  }

  function dialFace(color, wired = {}, size = large) {
    const { side, rim, disc } = size, middle = side / 2, reach = disc / 2, way = color && [Math.cos(2 * PI * color.hue), -Math.sin(2 * PI * color.hue)];
    const sight = color && spotOf(color, size), far = color && way.map(n => middle + n * reach);
    const layer = paint => instruments.face(side, side, paint).absolute().inset(0);
    return gp.div().relative().size(side)
      .child(layer(({ draw }) => {
        const ring = (inset, fill, shadow) => draw.circle(middle, middle, middle - inset, { fill, ...shadow });
        ring(0, linear("#43474a", "#ffffff"), { shadow: { y: 2, blur: 2, color: "#00000070" } });
        ring(1, "#101314");
        ring(2, linear("#676f72", "#292c2d"));
        ring(3.5, linear("#3f4548", "#202426"));
        ring(rim * 11 / 16, linear("#080b0b", "#757d81"));
        ring(rim - 1, "#0b1012");
      }))
      .child(rainbow(size))
      .child(layer(({ draw, line, head }) => {
        if (!color) return;
        const { mint, ivory } = instruments, around = r => r > 0 ? gp.oval([middle, middle], r) : "";
        const angle = -2 * PI * color.hue, [c, s] = way, out = color.saturation * reach, end = reach - slot;
        const spot = (along, across) => `${middle + along * c - across * s} ${middle + along * s + across * c}`;
        const lane = wired.hue === wired.saturation ? "" : wired.saturation ? around(out + slot) + around(out - slot)
          : `M${spot(0, -slot)}L${spot(end, -slot)}A${slot} ${slot} 0 0 1 ${spot(end, slot)}L${spot(0, slot)}A${slot} ${slot} 0 0 1 ${spot(0, -slot)}Z`;
        if (wired.hue || wired.saturation) draw.path(around(reach) + lane, { fill: "#0d1417c4" });
        if (wired.hue && wired.saturation) {
          line(middle, middle, ...far, mint, 1.4);
          draw.circle(middle, middle, out, { stroke: mint, strokeWidth: 1.4 });
          return draw.circle(...sight, 5, { fill: gp.hex(join(color)), stroke: mint, strokeWidth: 2 });
        }
        if (lane) {
          draw.path(lane, { stroke: "#0b1012", strokeWidth: 1.6 });
          if (wired.hue) for (let i = 0; i <= 10; i++) for (const side of [1, -1])
            draw.path(`M${spot(end * i / 10, side * (slot + 3))}L${spot(end * i / 10, side * (slot + (i % 5 ? 6 : 9)))}`, { stroke: instruments.low, strokeWidth: 1.2 });
          for (const side of [1, -1]) head(sight.map((n, axis) => n + side * 13 * (wired.hue ? way[axis] : [-s, c][axis])), angle + (side < 0 ? PI : 0) + (wired.hue ? 0 : PI / 2), ivory);
        }
        const ring = (inset, fill, shadow) => draw.circle(...sight, knob - inset, { fill, ...shadow });
        ring(0, "#15191b", { shadow: { y: 2.6, blur: 2.4, color: "#030507d9" } });
        ring(1, linear("#ffffff", "#83898a"));
        ring(3, linear("#111717", "#545e5d"));
        ring(4.5, gp.hex(join(color)));
      }));
  }

  function stripFace(color, wired) {
    return instruments.face(strip, side, p => {
      const { draw } = p;
      draw.rect(35, rim - 2, 16, disc + 4, { radius: 4, fill: linear("#0c1013", "#3e4648"), shadow: { y: 1, blur: 0.4, color: "#ffffffcc" } });
      draw.rect(37, rim, 12, disc, { radius: 2, fill: linear(color ? gp.hex(join({ ...color, value: 1 })) : "#828b8d", "#000000") });
      if (wired) return instruments.gauge(p, 8, rim - 2, 24, disc + 4, color?.value);
      draw.rect(13, rim, 6, disc, { radius: 3, fill: linear("#0b1011", "#353c3e"), shadow: { y: 1, blur: 0.5, color: "#ffffffdc" } });
      for (let i = 0; i <= 10; i++) draw.rect(25, rim + disc * i / 10 - 0.5, i % 5 ? 3 : 6, 1, { fill: i % 5 ? "#656d6f" : instruments.ink });
      if (!color) return;
      const y = rim + disc * (1 - color.value) - 13, radius = 3.5;
      draw.rect(1, y, 30, 26, { radius, fill: "#15191b", shadow: { y: 3.5, blur: 3, color: "#00000088" } });
      draw.rect(1, y, 30, 26, { radius, fill: linear("#545b5d", "#15191b"), shadow: { y: 2, blur: 0.5, color: "#0b0e10" } });
      for (const edge of [y, y + 19])
        draw.rect(1, edge, 30, 7, { radius, fill: linear("#82898c", "#2d3234"), stroke: "#101216cc", strokeWidth: 0.8 });
      draw.rect(1, y + 11, 30, 4, { fill: instruments.ivory });
    });
  }

  const end = 14, thumb = 20;
  function slide({ from, taken, settled }, held, { width: span = width, min: low = 0, max: high = 1, stops } = {}) {
    const travel = span - 2 * end, long = high - low, at = taken([end + travel * unit((held - low) / long), from.y], thumb / 2);
    return at && max(low, min(high, settled(low + long * (at[0] - end) / travel, long / travel, stops)));
  }
  function slider(share, ground, { width: span = width, off = false, wired = false, middle } = {}) {
    const travel = span - 2 * end;
    return instruments.face(span, 40, p => {
      if (wired) return instruments.gauge(p, end - 2, 11, travel + 4, 17, share, middle);
      const { draw, line } = p, left = end + travel * unit(share) - thumb / 2;
      draw.rect(end - 3, 10, travel + 6, 19, { radius: 4, fill: linear("#6e7678", "#ffffff") });
      draw.rect(end - 2, 11, travel + 4, 16, { radius: 3, fill: "#161c1d" });
      ground(draw, end, 13, travel, 12);
      for (let i = 0; i <= 10; i++) {
        const mark = end + travel * i / 10;
        line(mark, 7, mark, i % 5 ? 5 : 2, off ? "#828b8d" : instruments.legend);
      }
      if (off) return draw.rect(left, 6, thumb, 26, { radius: 3, fill: "#b9c1c2", stroke: "#828b8d", strokeWidth: 1 });
      draw.rect(left, 6, thumb, 27, { radius: 3, fill: linear("#51595b", "#14191b"), shadow: { y: 2, blur: 2, color: "#0b101384" } });
      for (const edge of [left, left + 14.5])
        draw.rect(edge, 6, 5.5, 25.5, { radius: 2.6, fill: linear("#80888b", "#2b3033"), stroke: "#171d1f", strokeWidth: 0.8 });
      draw.rect(left + 8.5, 6, 3, 25.5, { fill: instruments.ivory });
    }).cursor("ew-resize");
  }
  const opacity = ([r, g, b, alpha = 1], options = {}) => slider(alpha, (draw, ...room) => {
    const tint = options.off ? "#828b8d" : gp.hex([r, g, b]);
    draw.checks(...room, 6);
    if (options.off) draw.rect(...room, { fill: "#d1d5d5a0" });
    draw.rect(...room, { fill: linear(tint + "00", tint, 90) });
  }, options);

  function sample(color, { width, height, code, free }) {
    const edge = width - code - 3;
    return instruments.face(width, height, ({ draw }) => {
      draw.rect(0, 0, width, height, { radius: 7, fill: linear("#101516", "#393f41"), shadow: { y: 1, blur: 0.5, color: "#ffffffdc" } });
      const w = edge - (code ? 6 : 3), h = height - 6;
      if (color) {
        draw.rect(3, 3, w, h, { radius: 4, fill: "#080e10" });
        if (color[3] < 1) draw.checks(4, 4, w - 2, h - 2, (h - 2) / 4);
        draw.rect(4, 4, w - 2, h - 2, { radius: 3, fill: gp.hex(color) });
        draw.rect(4, 4, w - 2, 6, { radius: 3, fill: linear("#ffffff4d", "#ffffff00") });
        draw.rect(5, height - 6, w - 4, 1, { fill: "#ffffff75" });
      } else draw.rect(3, 3, w, h, { radius: 4, fill: linear("#1c2729", "#465757") });
      if (!code) return;
      draw.rect(edge, 3, code, h, free ? { radius: 4, fill: "#fffdf3", stroke: "#b4b7ad" }
        : { radius: 4, fill: linear("#101a1e", "#243537"), stroke: "#101718", strokeWidth: 1, shadow: { y: 1, blur: 0.7, color: "#ffffff30" } });
    }).absolute().inset(0);
  }

  const place = (box, left, top) => box.absolute().left(left).top(top);
  function mixing(color, drag, wired = {}) {
    const held = (part, cursor, locked, face) => face.cursor(cursor).onDrag(!locked && drag(part));
    return [
      held("wheel", "crosshair", wired.hue && wired.saturation, dialFace(color, wired)),
      held("value", "ns-resize", wired.value, stripFace(color, wired.value).size(strip, side)),
    ];
  }
  const seeThrough = shape => (shape?.tuple ?? shape)?.length === 4 || !!shape?.union?.some(seeThrough);

  function picker(held, drag, { alpha, code } = {}) {
    const margin = 14, [round, strip] = mixing(held && split(held), drag), rows = [];
    if (code) rows.push([bar, code]);
    if (alpha) rows.push([40, opacity(held ?? [1, 1, 1], { off: !held }).onDrag(held && drag("opacity"))]);
    const face = gp.div().relative().child(place(round, margin, margin)).child(place(strip, margin + side + gap, margin));
    let high = margin + side;
    for (const [height, row] of rows) {
      face.child(place(row.size(width, height), margin, high + gap));
      high += gap + height;
    }
    return ui.fixed(width + 2 * margin, high + margin, face.size(width + 2 * margin, high + margin));
  }
  function popup(context, key, { alpha, coded, binding, path }) {
    const where = path && writePath(path), held = valueAt(context.config[binding], where)?.map(unit) ?? null;
    return picker(held, part => ui.action("$gemma.color", given({ binding, path: where, part })), { alpha, code: coded && box(context, key, { width, height: bar, alpha, binding, path }) });
  }

  function box(context, key, { width, height, color, action, alpha, opens, binding = key, path, connected = context.ports[key]?.connected ?? false }) {
    const { config, ports } = context, free = Object.hasOwn(config, binding) && !connected;
    const held = action ? color : connected ? ports[key].value : color ?? valueAt(config[binding], path && writePath(path)) ?? null, shown = held && held.slice(0, alpha ? 4 : 3).map(unit), text = hex(shown);
    const code = width < 130 ? 0 : text.length > 7 ? 106 : 79;
    const box = gp.div().relative().size(width, height).child(sample(shown, { width, height, code, free }));
    if (free && opens) box.child(place(gp.div(), 0, 0).size(width - code, height)
      .onPress(context.open(key, () => popup(context, key, { alpha, coded: !code, binding, path }))));
    if (code) {
      const print = gp.text(text).absolute().right(3).top(3).size(code, height - 6).center()
        .fontSize(14).weight(600).color(connected ? instruments.mint : free ? instruments.ink : instruments.low);
      box.child(free ? print.edit(binding, { path, text: held ? text : "", action }) : print);
    }
    return connected ? box.locked() : box;
  }

  function field(context, key, { width = fieldSize.width, height = fieldSize.height, color, alpha = seeThrough(context.ports[key]?.shape) } = {}) {
    return ui.fixed(width, height, box(context, key, { width, height, color, alpha, opens: true }));
  }

  function list(context, group, { width = fieldSize.width, cover = () => null } = {}) {
    const { ports } = context, { height } = fieldSize, cross = 24, span = width - cross;
    return ui.column([...rowsOf(ports, group).map(name => {
      const row = gp.div().relative().size(width, height), covered = cover(ports[name].value);
      row.child(covered ? covered.absolute().left(0).top(0).size(span, height)
        : box(context, name, { width: span, height, binding: group, path: [Number(name.slice(group.length))], alpha: seeThrough(ports[name].shape), opens: true }));
      return ui.ports(ui.fixed(width, height, row.child(place(instruments.crossKey(ui.remove(name), cross, height), span, 0))), { input: name });
    }), instruments.addInput(group)]);
  }

  function wheel(context, key, { color, code, action, type, wired }) {
    const [round, strip] = mixing(color, part => ui.action(action, part), wired);
    return gp.div().relative().size(width, side + gap + bar).child(place(round, 0, 0)).child(place(strip, side + gap, 0))
      .child(place(box(context, key, { width, height: bar, alpha: true, color: code, action: type, connected: Object.values(wired).some(Boolean) }), 0, side + gap));
  }

  return { read, split, join, moved, typed, turn, turned, picker, field, list, wheel, dial: dialFace, small, opacity, slider, slide };
})();
