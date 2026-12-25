function dimensionPx(n, name) {
  if (!Number.isFinite(n) || n <= 0 || n > 16384)
    throw RangeError(name + " must be positive and at most 16384");
  return n;
}

function length(n) {
  if (Number.isFinite(n) && Math.abs(n) <= 1e6) return n + "px";
  if (
    typeof n === "string" &&
    /^(auto|-?\d+(\.\d+)?(px|%|rem))$/.test(n) &&
    (n === "auto" || Math.abs(parseFloat(n)) <= 1e6)
  )
    return n;
  throw TypeError("Expected a finite length, percentage or auto");
}

function edges(x, y = x) {
  return { left: length(x), right: length(x), top: length(y), bottom: length(y) };
}

function rounding(r) {
  const radius = length(r);
  return { top_left: radius, top_right: radius, bottom_left: radius, bottom_right: radius };
}

function addStyle(style, patch) {
  for (const key in patch) {
    const value = patch[key];
    if (value === undefined) throw TypeError("Missing style value for " + key);
    const parts = value && typeof value === "object" && !Array.isArray(value) && key !== "background";
    style[key] = parts && style[key] ? { ...style[key], ...value } : value;
  }
  return style;
}

function styleOf(look) {
  const { data, items } = typeof look === "function" ? look(new Element()) ?? {} : {}, { style, ...more } = data ?? {};
  if (!style || items.length || Object.keys(more).length) throw TypeError("Expected a look, for example look => look.opacity(0.5)");
  return style;
}

const elementTag = Symbol.for("gemma.ui.element");
const isElement = value => value?.[elementTag] === true;
class Element {
  get [elementTag]() {
    return true;
  }
  constructor(data = {}) {
    this.data = data;
    this.items = [];
    this.fresh = false;
  }
  style(patch) {
    const { data } = this;
    data.style = addStyle(this.fresh ? data.style : { ...data.style }, patch);
    this.fresh = true;
    return this;
  }
  id(id) {
    this.data.id = id;
    return this;
  }
  child(child) {
    if (typeof child === "string" || typeof child === "number") child = gp.text(child);
    if (!isElement(child)) throw TypeError("Expected a gp element inside a slot");
    this.items.push(child);
    return this;
  }
  children(children) {
    for (const item of children) this.child(item);
    return this;
  }
  ports(ports) {
    (this.data.anchors ??= []).push({ ...ports });
    return this;
  }
  locked() {
    this.data.locked = true;
    return this;
  }
  onPress(action, { joins } = {}) {
    if (!action) return this.locked();
    this.data.press = joins ? { ...action, joins } : action;
    return this;
  }
  onRightPress(action) {
    if (action?.type !== "action") throw TypeError("Right presses require a named action");
    this.data.rightPress = action;
    return this;
  }
  onDrag(action, { follows } = {}) {
    if (!action) return this.locked();
    this.data.drag = follows ? { ...action, follows } : action;
    return this;
  }
  edit(binding, { path, below, action, text, ...rules } = {}) {
    this.data.edit = given({
      binding: named(binding), path: path && writePath(path), below: below && writePath(below), action, text, rules: numberRules(rules),
    });
    return this;
  }
  hover(look) {
    this.data.hover = styleOf(look);
    return this;
  }
  active(look) {
    this.data.active = styleOf(look);
    return this;
  }
  armed(look) {
    this.data.armed = styleOf(look);
    return this;
  }
  sent(look, control) {
    this.data.sent = { ...(control && { control }), style: styleOf(look) };
    return this;
  }
  cursor(name) {
    const cursors = {
      pointer: "PointingHand",
      crosshair: "Crosshair",
      grab: "OpenHand",
      grabbing: "ClosedHand",
      text: "IBeam",
      "ew-resize": "ResizeLeftRight",
      "ns-resize": "ResizeUpDown",
    };
    return this.style({ mouse_cursor: cursors[name] ?? name });
  }
  flex() {
    return this.style({ display: "Flex" });
  }
  flex1() {
    return this.style({ flex_grow: 1, flex_shrink: 1, flex_basis: "0%" });
  }
  grow(n = 1) {
    return this.style({ flex_grow: n });
  }
  shrink(n = 1) {
    return this.style({ flex_shrink: n });
  }
  itemsCenter() {
    return this.style({ align_items: "Center" });
  }
  justifyCenter() {
    return this.style({ justify_content: "Center" });
  }
  center() {
    return this.flex().itemsCenter().justifyCenter();
  }
  gap(n) {
    return this.style({ gap: { width: length(n), height: length(n) } });
  }
  width(n) {
    return this.style({ size: { width: length(n) } });
  }
  height(n) {
    return this.style({ size: { height: length(n) } });
  }
  size(w, h = w) {
    return this.width(w).height(h);
  }
  sizeFull() {
    return this.size("100%");
  }
  minWidth(n) {
    return this.style({ min_size: { width: length(n) } });
  }
  maxWidth(n) {
    return this.style({ max_size: { width: length(n) } });
  }
  padding(x, y = x) {
    return this.style({ padding: edges(x, y) });
  }
  paddingX(n) {
    return this.style({ padding: { left: length(n), right: length(n) } });
  }
  margin(x, y = x) {
    return this.style({ margin: edges(x, y) });
  }
  absolute() {
    return this.style({ position: "Absolute" });
  }
  relative() {
    return this.style({ position: "Relative" });
  }
  inset(n) {
    return this.style({ inset: edges(n) });
  }
  top(n) {
    return this.style({ inset: { top: length(n) } });
  }
  bottom(n) {
    return this.style({ inset: { bottom: length(n) } });
  }
  left(n) {
    return this.style({ inset: { left: length(n) } });
  }
  right(n) {
    return this.style({ inset: { right: length(n) } });
  }
  bg(color) {
    return this.style({ bg: color });
  }
  opacity(n) {
    return this.style({ opacity: n });
  }
  rounded(n) {
    return this.style({ corner_radii: rounding(n) });
  }
  border(n, color) {
    return this.style({ border_widths: edges(n), border_color: color });
  }
  overflowHidden() {
    return this.style({ overflow: { x: "Hidden", y: "Hidden" } });
  }
  color(color) {
    return this.style({ text: { color } });
  }
  fontSize(n) {
    return this.style({ text: { font_size: length(n) } });
  }
  fontFamily(name) {
    return this.style({ text: { font_family: name } });
  }
  truncate() {
    return this.overflowHidden().style({ text: { white_space: "Nowrap", text_overflow: { Truncate: "…" } } });
  }
  build(width, height, depth = 0) {
    if (depth > 32) throw RangeError("UI elements are nested too deeply");
    const data = { ...this.data };
    let { items } = this;
    this.fresh = false;
    if (this.paint) {
      const size = { width: this.paint.w ?? width, height: this.paint.h ?? height }, draw = new Drawing();
      const result = this.paint.paint({ draw, ...size });
      if (result?.then) throw TypeError("Canvas painting must be synchronous");
      const [commands, ...over] = [...draw.layers, draw.commands];
      data.canvas = { ...size, commands };
      if (over.length) items = [...over.filter(layer => layer.length !== 0).map(layer => layer instanceof Element ? layer
        : gp.canvas(({ draw }) => { draw.commands = layer; }, size).absolute().inset(0)), ...items];
    }
    if (items.length) data.children = items.map(child => child.build(width, height, depth + 1));
    return data;
  }
}

class Drawing {
  layers = [];
  commands = [];
  rect(x, y, width, height, options = {}) {
    this.commands.push({ ...options, op: "rect", x, y, width, height });
  }
  circle(x, y, radius, options = {}) {
    this.rect(x - radius, y - radius, 2 * radius, 2 * radius, { ...options, radius });
  }
  path(d, options = {}) {
    this.commands.push({ ...options, op: "path", d });
  }
  line(x1, y1, x2, y2, { color = "#ffffff", width = 1, ...options } = {}) {
    this.path("M" + x1 + " " + y1 + "L" + x2 + " " + y2, { stroke: color, strokeWidth: width, ...options });
  }
  text(x, y, value, options = {}) {
    this.commands.push({ ...options, op: "text", x, y, text: String(value) });
  }
  checks(x, y, width, height, size, opacity = 1) {
    if (width <= 0 || height <= 0) return;
    const [light, dark] = host.checks.map(color => gp.fade(color, opacity));
    const bands = (length, from) => {
      const all = [];
      for (let at = length / 2 % size + from; at < length; at += 2 * size)
        if (at + size > 0) all.push([Math.max(0, at), Math.min(length, at + size)]);
      return all;
    };
    const stripes = [
      ...bands(width, -size).map(([from, to]) => [[from, 0], [to, 0], [to, height], [from, height]]),
      ...bands(height, 0).map(([from, to]) => [[0, from], [width, from], [width, to], [0, to]]),
    ];
    this.rect(x, y, width, height, { fill: light });
    this.path(stripes.map(stripe => gp.trail(stripe.map(([a, b]) => [x + a, y + b]), true)).join(""), { fill: dark });
  }
  image(picture, x, y, width, height, { opacity = 1 } = {}) {
    const near = Math.max(1, 64 / Math.max(width, height));
    const [w, h] = [width, height].map(n => Math.max(1, Math.min(1024, Math.round(n * near))));
    this.layers.push(this.commands,
      gp.image(picture, { width: w, height: h }).absolute().left(x).top(y).size(width, height).opacity(opacity));
    this.commands = [];
  }
}

function tinted(numbers, step) {
  const { display } = globalThis[Symbol.for("gemma.core")].light, out = new Uint8Array(4 * numbers.length / step);
  const length = i => step === 2 ? Math.hypot(numbers[i], numbers[i + 1]) : Math.abs(numbers[i]);
  let most = 1;
  for (let i = 0; i < numbers.length; i += step) if (length(i) > most && length(i) < Infinity) most = length(i);
  const top = gp.roundUp(most);
  for (let i = 0, at = 0; i < numbers.length; i += step, at += 4) {
    const long = length(i), share = Math.min(1, long / top) || 0, x = numbers[i] / long, y = step === 2 ? numbers[i + 1] / long : 0;
    const tint = step === 2 ? [x, 0.866 * y - 0.5 * x, -0.866 * y - 0.5 * x].map(n => (0.5 + 0.5 * n) ** 2) : x < 0 ? [0.05, 0.25, 1] : [1, 1, 1];
    for (let k = 0; k < 3; k++) out[at + k] = share && 255 * display(share * tint[k]) + 0.5;
    out[at + 3] = 255;
  }
  return out;
}

const shrunk = new WeakMap();
function shrink(image, columns, rows) {
  const known = shrunk.get(image), wanted = columns + " " + rows;
  if (known?.wanted === wanted) return known.small;
  const media = globalThis[Symbol.for("gemma.media")], view = media.view(image);
  if (!view) return null;
  const { width, height, format } = view, close = width < 1.5 * columns && height < 1.5 * rows;
  if (close) [columns, rows] = [width, height];
  let pixels = view.print;
  if (!close || format !== "bgra8") {
    const numbers = format.endsWith("32f") && (format === "rg32f" ? 2 : 1), seen = media.glance(image, numbers ? format : "rgba8");
    if (!seen) return null;
    const { data } = media.shrink(seen, seen.data, columns, rows);
    pixels = media.print(numbers ? tinted(data, numbers) : data);
  }
  const small = { columns, rows, pixels };
  shrunk.set(image, { wanted, small });
  return small;
}

const byte = n => Math.round(255 * Math.max(0, Math.min(1, n))).toString(16).padStart(2, "0");
const channel = (color, i) => parseInt(color.slice(1 + 2 * i, 3 + 2 * i), 16);

const gp = Object.freeze({
  linear(from, to, angle = 180) {
    if (!Number.isFinite(angle)) throw TypeError("Expected a finite gradient angle");
    return { from, to, angle: angle % 360 };
  },
  round: n => Math.round(n * 100) / 100,
  point: ([x, y]) => gp.round(x) + " " + gp.round(y),
  trail: (points, closed) => "M" + points.map(gp.point).join("L") + (closed === true ? "Z" : ""),
  oval([x, y], across, up = across) {
    const half = way => `a${gp.point([across, up])} 0 0 1 ${gp.round(way * across)} 0`;
    return `M${gp.point([x - across, y])}${half(2)}${half(-2)}Z`;
  },
  hex: channels => "#" + channels.map(byte).join(""),
  fade: (color, share) => color + byte(share),
  blend: (from, to, share) => gp.hex([0, 1, 2].map(i => (channel(from, i) * (1 - share) + channel(to, i) * share) / 255)),
  view({ x = 0, y = 0, width, height }, scale, center = [0, 0]) {
    const left = x + width / 2 - center[0] * scale, top = y + height / 2 + center[1] * scale;
    return {
      scale, center, matrix: [scale, 0, 0, -scale, left, top],
      at: ([across, up]) => [left + across * scale, top - up * scale],
      from: ([across, down]) => [(across - left) / scale, (top - down) / scale],
    };
  },
  fit(size, room, rim = 0, center) {
    const sides = Array.isArray(size) ? size : [size.width, size.height], { x = 0, y = 0, width, height } = room;
    const tight = Math.min((width - 2 * rim) / sides[0], (height - 2 * rim) / sides[1]), scale = tight < Infinity ? tight : 1;
    const [w, h] = sides.map(n => Math.max(1, n * scale));
    return { ...gp.view(room, scale, center), box: [x + (width - w) / 2, y + (height - h) / 2, w, h] };
  },
  within: ([across, down], { x = 0, y = 0, width, height }, rim = 0) =>
    [Math.max(x + rim, Math.min(x + width - rim, across)), Math.max(y + rim, Math.min(y + height - rim, down))],
  roundUp(n, steps = [1, 2, 5]) {
    const power = 10 ** Math.floor(Math.log10(n) + 1e-9), digit = n / power;
    return Number((power * (steps.find(step => digit <= step * (1 + 1e-9)) ?? 10)).toPrecision(2));
  },
  div: () => new Element(),
  row: () => new Element().flex().itemsCenter(),
  text: text => new Element({ text: String(text ?? "—") }),
  svg(markup, { width = 212, height = 100 } = {}) {
    if (typeof markup !== "string" || !markup.trim()) throw TypeError("Expected inline SVG markup");
    if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
      throw RangeError("SVG dimensions must be integers from 1 to 1024");
    return new Element({ image: { markup, width, height } }).size(width, height);
  },
  image(picture, { width, height, density = 2 } = {}) {
    if (!picture?.texture) throw TypeError("Expected a picture");
    if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
      throw RangeError("Image dimensions must be integers from 1 to 1024");
    const fit = (size, room) => Math.max(1, Math.min(2048, size, Math.round(room * density)));
    const small = shrink(picture, fit(picture.texture.width, width), fit(picture.texture.height, height));
    return new Element(small ? { image: { width, height, ...small } } : {}).size(width, height);
  },
  canvas(paint, { width, height } = {}) {
    if (typeof paint !== "function") throw TypeError("Expected a canvas painter");
    if (width !== undefined) dimensionPx(width, "Canvas width");
    if (height !== undefined) dimensionPx(height, "Canvas height");
    const item = new Element().sizeFull();
    item.paint = { w: width, h: height, paint };
    return item;
  },
});
