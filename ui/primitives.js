const components = Object.create(null);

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

function corners(r) {
  const radius = length(r);
  return { top_left: radius, top_right: radius, bottom_left: radius, bottom_right: radius };
}

function mergeStyle(base, patch) {
  const style = { ...base };
  for (const [key, value] of Object.entries(patch)) {
    if (value === undefined) throw TypeError("Missing style value for " + key);
    if (value && typeof value === "object" && !Array.isArray(value) && key !== "background")
      style[key] = { ...style[key], ...value };
    else style[key] = value;
  }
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
  }
  style(patch) {
    this.data.style = mergeStyle(this.data.style, patch);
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
  onPress(action) {
    this.data.press = action;
    return this;
  }
  onRightPress(action) {
    if (action?.type !== "action") throw TypeError("Right presses require a named action");
    this.data.rightPress = action;
    return this;
  }
  onDrag(action) {
    this.data.drag = action;
    return this;
  }
  hover(style) {
    this.data.hover = style;
    return this;
  }
  active(style) {
    this.data.active = style;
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
  flexNone() {
    return this.style({ flex_grow: 0, flex_shrink: 0, flex_basis: "auto" });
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
  justifyBetween() {
    return this.style({ justify_content: "SpaceBetween" });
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
  minHeight(n) {
    return this.style({ min_size: { height: length(n) } });
  }
  maxHeight(n) {
    return this.style({ max_size: { height: length(n) } });
  }
  padding(x, y = x) {
    return this.style({ padding: edges(x, y) });
  }
  paddingX(n) {
    return this.style({ padding: { left: length(n), right: length(n) } });
  }
  paddingY(n) {
    return this.style({ padding: { top: length(n), bottom: length(n) } });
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
    return this.style({ corner_radii: corners(n) });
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
  weight(n) {
    return this.style({ text: { font_weight: n } });
  }
  bold() {
    return this.weight(700);
  }
  truncate() {
    return this.overflowHidden().style({ text: { white_space: "Nowrap", text_overflow: { Truncate: "…" } } });
  }
  build(width, height, depth = 0) {
    if (depth > 32) throw RangeError("UI elements are nested too deeply");
    const data = { ...this.data };
    let { items } = this;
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
  polyline(points, { color = "#ffffff", width = 1, ...options } = {}) {
    if (points.length > 1)
      this.path("M" + points.map(p => p.join(" ")).join("L"), {
        stroke: color,
        strokeWidth: width,
        ...options,
      });
  }
  text(x, y, value, options = {}) {
    this.commands.push({ ...options, op: "text", x, y, text: String(value) });
  }
  image(picture, x, y, width, height, { opacity = 1 } = {}) {
    const near = Math.max(1, 64 / Math.max(width, height));
    const [w, h] = [width, height].map(n => Math.max(1, Math.min(1024, Math.round(n * near))));
    this.layers.push(this.commands,
      gp.image(picture, { width: w, height: h }).absolute().left(x).top(y).size(width, height).opacity(opacity));
    this.commands = [];
  }
}

function whole(data, one) {
  if (one) {
    const out = Buffer.alloc(4 * data.length, 255);
    for (let i = 0, at = 0; i < data.length; i++, at += 4) out[at] = out[at + 1] = out[at + 2] = data[i];
    return out;
  }
  for (let at = 0; at < data.length; at += 4) if (!data[at + 3]) data[at] = data[at + 1] = data[at + 2] = 0;
  return Buffer.from(data.buffer, data.byteOffset, data.byteLength);
}

function mean(data, one, width, height, columns, rows) {
  const sums = new Float64Array(4 * columns * rows), counts = new Float64Array(columns * rows);
  const across = Int32Array.from({ length: width }, (_, x) => Math.floor(x * columns / width));
  for (let y = 0, i = 0; y < height; y++) {
    const row = Math.floor(y * rows / height) * columns;
    for (let x = 0; x < width; x++, i++) {
      const at = row + across[x], alpha = one ? 255 : data[4 * i + 3];
      for (let c = 0; c < 3; c++) sums[4 * at + c] += (one ? data[i] : data[4 * i + c]) * alpha;
      sums[4 * at + 3] += alpha;
      counts[at]++;
    }
  }
  const out = Buffer.alloc(4 * columns * rows);
  for (let at = 0; at < counts.length; at++) {
    const alpha = sums[4 * at + 3];
    if (!alpha) continue;
    for (let c = 0; c < 3; c++) out[4 * at + c] = Math.round(sums[4 * at + c] / alpha);
    out[4 * at + 3] = Math.round(alpha / counts[at]);
  }
  return out;
}

const shrunk = new WeakMap();
function shrink(image, columns, rows) {
  const known = shrunk.get(image), wanted = columns + " " + rows;
  if (known?.wanted === wanted) return known.small;
  const seen = globalThis[Symbol.for("gemma.core")].glance(image);
  if (!seen) return null;
  const { width, height, format, data } = seen;
  if (format === "r32f") throw TypeError("Expected a picture with 8 bits a channel");
  if (width < 1.5 * columns && height < 1.5 * rows) [columns, rows] = [width, height];
  const one = format === "r8";
  const out = columns === width && rows === height ? whole(data, one) : mean(data, one, width, height, columns, rows);
  const small = { columns, rows, pixels: globalThis[Symbol.for("gemma.media")].print(out) };
  shrunk.set(image, { wanted, small });
  return small;
}

const gp = Object.freeze({
  linear(from, to, angle = 180) {
    if (!Number.isFinite(angle)) throw TypeError("Expected a finite gradient angle");
    return { from, to, angle: angle % 360 };
  },
  div: () => new Element(),
  row: () => new Element().flex().itemsCenter(),
  column: () => new Element().flex().style({ flex_direction: "Column" }),
  text: text => new Element({ text: String(text ?? "—") }),
  readout: source => new Element({ source }),
  svg: (markup, options) => new Element({ image: ui.svg(markup, options) }),
  image(picture, { width, height, density = 2 } = {}) {
    if (!picture?.texture) throw TypeError("Expected a picture");
    if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
      throw RangeError("Image dimensions must be integers from 1 to 1024");
    const fit = (size, room) => Math.max(1, Math.min(2048, size, Math.round(room * density)));
    const small = shrink(picture, fit(picture.texture.width, width), fit(picture.texture.height, height));
    return new Element(small ? { image: { type: "svg", width, height, ...small } } : {});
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
