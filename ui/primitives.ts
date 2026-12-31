type Style = Record<string, unknown>;
interface Command extends Style { readonly op: string }
interface Act extends Press { readonly name?: string; readonly binding?: string; readonly path?: string; readonly action?: string; readonly rules?: Measure; readonly data?: unknown; readonly joins?: number; readonly follows?: boolean; readonly area?: Area }
interface Edited {
  readonly binding: string; readonly path?: string; readonly below?: string; readonly next?: string; readonly previous?: string; readonly action?: string;
  readonly text?: unknown; readonly unit?: string; readonly rules?: Measure;
}
interface Area { readonly at?: Vector2; readonly size: Vector2; readonly d?: string; readonly reach?: number; readonly filled?: boolean }
type Way = "press" | "rightPress" | "drag" | "scroll";
interface Data {
  mount?: { readonly field: string; readonly child?: string; readonly mode: "slot" | "box" | "grip" };
  id?: string;
  style?: Style;
  text?: string;
  image?: Size & ({ readonly markup: string } | { readonly columns: number; readonly rows: number; readonly pixels: Print });
  canvas?: Size & { readonly commands: readonly Command[]; readonly open?: number; readonly clip?: Numbers };
  anchors?: (Ends & Brought)[];
  port?: { readonly name: string; readonly input: boolean; readonly toward: Toward };
  words?: { readonly binding: string; readonly label?: string; readonly language?: string; readonly help?: unknown; readonly page?: object };
  shows?: { readonly what: "title" | "state" | "icon" | "words"; readonly port?: string; readonly input?: boolean };
  holds?: "face" | "row" | "column";
  rides?: boolean;
  shut?: Style;
  locked?: boolean;
  block?: Area;
  press?: Act;
  rightPress?: Act;
  scroll?: Act;
  drag?: Act;
  turn?: number;
  edit?: Edited;
  hover?: Style;
  active?: Style;
  armed?: Style;
  sent?: { readonly control?: string; readonly style: Style };
  children?: readonly Data[];
}
interface Shell { readonly look: Style; readonly before: readonly Element[]; readonly after: readonly Element[]; readonly body: Data; root?: Data }

function kept<K, T>(limit: number) {
  const known = new Map<K, T>();
  return (key: K, make: () => T) => {
    if (known.has(key)) return known.get(key)!;
    const made = make();
    if (known.size >= limit) known.delete(known.keys().next().value!);
    known.set(key, made);
    return made;
  };
}

function dimensionPx(n: number, name: string) {
  if (!Number.isFinite(n) || n <= 0 || n > 16384)
    throw RangeError(name + " must be positive and at most 16384");
  return n;
}

function length(n: Length) {
  if (typeof n === "number" && Math.abs(n) <= 1e6) return n + "px";
  if (
    typeof n === "string" &&
    /^(auto|-?\d+(\.\d+)?(px|%|rem))$/.test(n) &&
    (n === "auto" || Math.abs(parseFloat(n)) <= 1e6)
  )
    return n;
  throw TypeError("Expected a finite length, percentage or auto");
}

function edges(x: Length, y = x) {
  return { left: length(x), right: length(x), top: length(y), bottom: length(y) };
}

function rounding(r: Length) {
  const radius = length(r);
  return { top_left: radius, top_right: radius, bottom_left: radius, bottom_right: radius };
}

function addStyle(style: Style, patch: Style) {
  for (const key in patch) {
    const value = patch[key];
    if (value === undefined) throw TypeError("Missing style value for " + key);
    const parts = value && typeof value === "object" && !Array.isArray(value) && key !== "background";
    style[key] = parts && style[key] ? { ...style[key], ...value } : value;
  }
  return style;
}

function styleOf(look: Look) {
  const made = typeof look === "function" && look(new Element()), { style, ...more } = isElement(made) ? made.data : {};
  if (!isElement(made) || !style || made.items.length || Object.keys(more).length) throw TypeError("Expected a look, for example look => look.opacity(0.5)");
  return style;
}

const currentCard = () => {
  const { card } = current();
  if (!card) throw TypeError("A card is made while display runs");
  return card;
};
const seatOf = () => {
  const { card } = current();
  return card ? card.at + card.count++ : "";
};
interface Place { readonly key: string; readonly path?: readonly string[]; readonly output: boolean }
function placeOf(name: string): Place {
  const { known, outputs } = currentCard(), own = named(name).replace(/^>/, ""), asks = own !== name, there = (key: string) => asks ? outputs.includes(key) : known(key) || outputs.includes(key);
  const parts = own.split("."), count = there(own) ? parts.length : parts.findLastIndex((_, i) => there(parts.slice(0, i).join("."))), key = parts.slice(0, count).join(".");
  if (!there(key)) throw Error((asks ? "unknown output " : "unknown setting ") + name);
  return given({ key, path: count < parts.length ? parts.slice(count) : undefined, output: asks || !known(key) });
}
function belowOf({ key, path }: Place) {
  const row = path?.findIndex((step, i) => /^\d+$/.test(step) && Array.isArray(valueAt(currentCard().value(key), i ? writePath(path.slice(0, i)) : undefined)) && !saidOf(key, path.slice(0, i)).some(({ type }) => type === "vector")) ?? -1;
  return path && row >= 0 ? path.with(row, String(Number(path[row]) + 1)) : undefined;
}
const endOf = (name: string) => {
  const { inputs, groups, outputs } = currentCard(), key = name.replace(/^>/, ""), input = key === name && (Object.hasOwn(inputs, key) || groups.includes(key));
  if (!input && !outputs.includes(key) && !currentCard().gone.includes(key)) throw Error("unknown port " + name);
  return { key, input };
};
const controlsOf = (action: unknown): string[] => typeof action === "function" ? Reflect.get(action, Symbol.for("gemma.controls")) ?? [] : Object.keys(action || {});
const presses = new WeakSet<object>();
function checkPress(action: unknown) {
  if (typeof action !== "function" && action !== false && (!action || typeof action !== "object" || Array.isArray(action))) throw TypeError("onPress expects a callback, changes, or false");
}
const isPress = (action: Press | Sets): action is Press => presses.has(action);
const elementTag = Symbol.for("gemma.ui.element");
const isElement = (value: unknown): value is Element => (value as Element | null | undefined)?.[elementTag] === true;
interface Painting { readonly w?: number; readonly h?: number; readonly paint: (canvas: Size & { readonly draw: Drawing }) => unknown }
type Ground = "glass" | "paper" | "metal" | "idle";
interface Under { readonly tone?: Ground; readonly inked?: boolean }
let ground: Under = { tone: "metal" };
function standing<T>(under: Under, build: () => T) {
  const before = ground;
  ground = under;
  try {
    return build();
  } finally {
    ground = before;
  }
}
const sideOf = (color: unknown): "glass" | "paper" | undefined => typeof color === "object" && color !== null ? sideOf((color as Style).from)
  : typeof color === "string" && /^#[0-9a-f]{6}/i.test(color) && !/^#.{6}[0-7].$/.test(color) ? [0.3, 0.59, 0.11].reduce((sum, share, i) => sum + share * channel(color, i), 0) < 128 ? "glass" : "paper" : undefined;
type Repaint = (previous: Data, value: number) => Data;
interface Gauge { readonly key: string; readonly output: boolean; readonly paint: Repaint }
interface Made extends Size { readonly root: Data | Element; readonly gauge?: Gauge }
type Heading = "inside" | "rail" | "none";
interface Seating { readonly gauge?: Gauge; readonly width: number; readonly least: number; readonly make: (width: number, height: number | undefined, name: Heading, words?: Style) => Made; readonly part?: string; readonly lines?: boolean }
const seats = new WeakMap<Data, Seating>();
interface Button { readonly port: string; readonly make: (width: number) => Made }
const buttons = new WeakMap<Data, Button>();
interface Brought { readonly input?: string; readonly output?: string; readonly add?: boolean }
function moored(data: Data, brings: Brought = {}) {
  const { ends } = currentCard();
  for (const anchor of data.anchors ?? []) for (const side of ["input", "output"] as const) {
    const key = anchor[side], name = side + ":" + key, soft = ends.get(name);
    if (key === undefined) continue;
    if (side === "input") currentCard().shown.add(key);
    if (soft) soft.anchors = soft.anchors?.filter(anchor => anchor[side] !== key);
    ends.set(name, null);
  }
  for (const side of ["input", "output"] as const) {
    const key = brings[side], name = side + ":" + key;
    if (key === undefined || ends.has(name)) continue;
    ends.set(name, data);
    data.anchors = [...data.anchors ?? [], { [side]: key, ...brings.add && { add: true } }];
  }
}
const portsIn = (names: readonly string[]) => names.filter(name => Object.hasOwn(currentCard().inputs, name));
const layered = (layers: readonly (Command[] | Element)[], size: Size, clip?: Numbers) => layers.filter(layer => layer instanceof Element || layer.length)
  .map(layer => layer instanceof Element ? layer : new Element({ canvas: { ...size, commands: layer, ...given({ clip }) } }).absolute().inset(0));
const pixelsOf = (length: unknown) => typeof length === "string" && length.endsWith("px") ? parseFloat(length) : undefined;
class Element implements Box {
  data: Data;
  items: Element[] = [];
  fresh = false;
  paint?: Painting;
  built?: Data;
  shell?: Shell;
  hands?: { [K in Way]?: Sets };
  area?: Area;
  seat?: Seating;
  slot?: string;
  button?: Button;
  brings?: Brought;
  room?: number;
  railed = false;
  get [elementTag]() {
    return true;
  }
  constructor(data: Data = {}) {
    this.data = data;
  }
  style(patch: Style) {
    const { data } = this;
    data.style = addStyle(this.fresh && data.style || { ...data.style }, patch);
    this.fresh = true;
    return this;
  }
  id(id: string) {
    this.data.id = id;
    return this;
  }
  child(child: Box | string | number) {
    if (typeof child === "string" || typeof child === "number") child = gp.text(child);
    if (!isElement(child)) throw TypeError("Expected a gp element inside a slot");
    this.items.push(child);
    return this;
  }
  children(children: Iterable<Box | string | number>) {
    for (const item of children) this.child(item);
    return this;
  }
  ports(ports: Ends) {
    const { input, output, at, label } = ports;
    const member = input && !output && label !== undefined && at === undefined && this.items.find(item => item.brings?.input === input && !item.brings.add);
    ((member || this).data.anchors ??= []).push(given({ input, output, at, label }));
    return this;
  }
  hide(name: string) {
    const { key, input } = endOf(name), card = currentCard();
    if (input) card.shown.add(key);
    card.hidden[input ? 0 : 1].set(key, card.connected(key, input));
    return this;
  }
  port(name: string, toward?: Toward) {
    if (typeof name !== "string" || !name) throw TypeError("A port needs a name");
    if (toward !== undefined && !["left", "right", "up", "down"].includes(toward)) throw TypeError(`A cable leaves a port "left", "right", "up" or "down", not ${JSON.stringify(toward)}`);
    const { key, input } = endOf(name);
    this.data.port = { name: key, input, toward: toward ?? (input ? "left" : "right") };
    return this;
  }
  locked() {
    this.data.locked = true;
    return this;
  }
  #answers(way: Way, sets: Sets) {
    this.hands = { ...this.hands, [way]: sets };
    return this;
  }
  onPress(action: Press | Sets | false, { joins }: { readonly joins?: number } = {}) {
    checkPress(action);
    if (action === false) return this.locked();
    if (!isPress(action)) return this.#answers("press", action);
    this.data.press = joins ? { ...action, joins } : action;
    return this;
  }
  onRightPress(action: Sets) {
    return this.#answers("rightPress", action);
  }
  [Symbol.for("gemma.scroll")](action: Sets) {
    return this.#answers("scroll", action);
  }
  onDrag(action: Press | Sets | Off, { follows }: { readonly follows?: boolean } = {}) {
    if (!action) return this.locked();
    if (!isPress(action)) return this.#answers("drag", action);
    this.data.drag = follows ? { ...action, follows } : action;
    return this;
  }
  edit(name: string, { path, below, next, previous, text, hint, rows, help, language, ...own }: Edit = {}) {
    const place = placeOf(name), { key: binding } = place;
    path ??= place.path;
    below ??= belowOf(place);
    if (!path && (rows || language || help)) {
      this.data.words = writing(binding, currentCard().label(binding), { rows, language, help, hint });
      delete this.data.text;
      return this;
    }
    if (hint && !this.data.text && !text) {
      this.data.text = hint;
      this.color(host.legend);
      text = "";
    }
    const to = (path?: Path) => path && writePath(path), ruled = Object.keys(given(own)).length || text === undefined && numeric(named(binding), path);
    this.data.edit = given({
      binding, path: to(path), below: to(below), next: to(next), previous: to(previous), text,
      rules: ruled ? rulesOf(named(binding), { path, ...own }) : undefined,
    });
    return this;
  }
  hover(look: Look) {
    this.data.hover = styleOf(look);
    return this;
  }
  active(look: Look) {
    this.data.active = styleOf(look);
    return this;
  }
  armed(look: Look) {
    this.data.armed = styleOf(look);
    return this;
  }
  sent(look: Look, control?: string) {
    this.data.sent = { ...(control && { control }), style: styleOf(look) };
    return this;
  }
  cursor(name: string) {
    const cursors: Table<string> = {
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
    return this.style({ display: "Flex", flex_direction: "Row" });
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
    return this.style({ display: "Flex" }).itemsCenter().justifyCenter();
  }
  gap(n: Length) {
    return this.style({ gap: { width: length(n), height: length(n) } });
  }
  width(n: Length) {
    return this.style({ size: { width: length(n) } });
  }
  height(n: Length) {
    return this.style({ size: { height: length(n) } });
  }
  size(w: Length, h = w) {
    return this.width(w).height(h);
  }
  sizeFull() {
    return this.size("100%");
  }
  minWidth(n: Length) {
    return this.style({ min_size: { width: length(n) } });
  }
  padding(x: Length, y = x) {
    return this.style({ padding: edges(x, y) });
  }
  paddingX(n: Length) {
    return this.style({ padding: { left: length(n), right: length(n) } });
  }
  absolute() {
    return this.style({ position: "Absolute" });
  }
  relative() {
    return this.style({ position: "Relative" });
  }
  inset(n: Length) {
    return this.style({ inset: edges(n) });
  }
  top(n: Length) {
    return this.style({ inset: { top: length(n) } });
  }
  bottom(n: Length) {
    return this.style({ inset: { bottom: length(n) } });
  }
  left(n: Length) {
    return this.style({ inset: { left: length(n) } });
  }
  right(n: Length) {
    return this.style({ inset: { right: length(n) } });
  }
  bg(color: Paint) {
    return this.style({ bg: color });
  }
  opacity(n: number) {
    return this.style({ opacity: n });
  }
  rounded(n: Length) {
    return this.style({ corner_radii: rounding(n) });
  }
  border(n: Length, color: string) {
    return this.style({ border_widths: edges(n), border_color: color });
  }
  overflowHidden() {
    return this.style({ overflow: { x: "Hidden", y: "Hidden" } });
  }
  color(color: string) {
    return this.style({ text: { color } });
  }
  fontSize(n: Length) {
    return this.style({ text: { font_size: length(n) } });
  }
  fontFamily(name: string) {
    return this.style({ text: { font_family: name } });
  }
  truncate() {
    return this.overflowHidden().style({ text: { white_space: "Nowrap", text_overflow: { Truncate: "…" } } });
  }
  #held(data: Data, at: string) {
    const { hands, wired, known, serial, guest } = currentCard(), ports = portsIn(controlsOf(this.hands?.drag));
    for (const [way, sets] of Object.entries(this.hands ?? {}) as [Way, Sets][]) {
      const cell = way === "press" && data.edit?.next;
      const names = Object.keys(sets), name = `$gemma.hand ${cell ? "cell" : way} ${at} ${serial}`, unknown = names.find(name => !known(name));
      if (unknown !== undefined) throw Error("unknown setting " + unknown);
      names.forEach(name => currentCard().shown.add(name));
      if (names.length && names.every(wired)) {
        if (way !== "rightPress") {
          data.locked = true;
          delete data.edit;
        }
        continue;
      }
      hands.set(name, sets);
      if (way === "press" && data.edit) {
        const { binding, path, rules, ...edit } = data.edit, value = valueAt(currentCard().value(binding), path);
        data.edit = given({ ...edit, binding, path, action: name, text: rules && !rules.words ? undefined : edit.text ?? data.text ?? value, rules: rules && !rules.words ? { from: value as number, ...rules } : rules });
      } else data[way] = given({ type: "hand", name, sets: guest ? names.filter(name => !wired(name)) : undefined, area: this.area });
      if (way === "drag" && ports.length && ports.every(wired)) data.style = { ...data.style, mouse_cursor: "PointingHand" };
    }
  }
  build(width?: number, height?: number, depth = 0, at = seatOf()): Data {
    if (depth > 32) throw RangeError("UI elements are nested too deeply");
    if (this.built) return this.built;
    const data = { ...this.data };
    if (data.id) at = "#" + data.id;
    const { bg, text } = data.style ?? {}, side = sideOf(bg);
    let { tone, inked = false }: Under = this.shell ? { tone: "metal" } : ground;
    if (!this.shell && text && Object.hasOwn(text, "color")) inked = true;
    if (!this.shell && side && side !== (tone === "metal" ? "paper" : tone)) {
      if (!inked) data.style = { ...data.style, text: { ...text as Style, color: side === "glass" ? host.ivory : host.ink } };
      tone = side;
    }
    return tone === ground.tone && inked === !!ground.inked ? this.#filled(data, width, height, depth, at) : standing({ tone, inked }, () => this.#filled(data, width, height, depth, at));
  }
  #filled(data: Data, width: number | undefined, height: number | undefined, depth: number, at: string): Data {
    if (this.button) buttons.set(data, this.button);
    if (data.words) currentCard().shown.add(data.words.binding);
    if (data.edit) currentCard().shown.add(data.edit.binding);
    if (data.port) {
      const { input, name } = data.port, card = currentCard();
      if (input) card.shown.add(name);
      const wired = card.hidden[input ? 0 : 1].get(name);
      if (wired !== undefined) data.style = { ...data.style, opacity: wired ? 0.42 : 0 };
    }
    if (this.brings?.input) currentCard().shown.add(this.brings.input);
    if (this.seat?.part && !this.brings) {
      const { key, output } = placeOf(this.seat.part);
      if (!output) currentCard().shown.add(key);
    }
    if (this.hands) this.#held(data, at);
    if (data.locked && this.area?.d) data.block = this.area;
    let { items } = this;
    this.fresh = false;
    if (this.seat) {
      const { seat } = this, { size = {}, text } = data.style ?? {}, own = pixelsOf((size as Style).height), make: Seating["make"] = (width, height, name) => seat.make(width, height, name, text as Style | undefined);
      const { width, height, root, gauge } = make(this.room ?? naturalOf(this), own, this.railed ? "rail" : "inside");
      seats.set(data, { ...seat, make, gauge });
      data.style = { position: "Relative", flex_shrink: 0, ...data.style, size: { width: length(width), height: length(height) } };
      data.children = [root instanceof Element ? root.build(width, height, depth + 1, at + "/~") : root];
    }
    if (this.paint) {
      const { w = width, h = height, paint } = this.paint, draw = new Drawing(), place = w === undefined || h === undefined ? currentCard().place() : undefined;
      const size = place?.room ?? { width: w ?? 1, height: h ?? 1 }, open = place?.at;
      const result = place && !place.room ? undefined : paint({ draw, ...size });
      if ((result as { readonly then?: unknown } | undefined)?.then) throw TypeError("Canvas painting must be synchronous");
      if (!draw.shapes) checkShapes(draw.layers.reduce((n, layer) => n + (layer instanceof Element ? 1 : layer.length), draw.commands.length));
      const over = [...draw.layers, draw.commands], commands = over[0] instanceof Element ? [] : over.shift() as Command[];
      data.canvas = { ...size, commands, ...given({ open }) };
      if (over.length) items = [...layered(over, size), ...items];
    }
    const build = (child: Element, i: number) => child.build(width, height, depth + 1, at + "/" + (child.slot ?? i));
    if (items.length || data.holds === "face") data.children = [...data.children ?? [], ...data.holds ? arranged(this, build) : items.map(build)];
    if (this.brings || data.anchors) moored(data, this.brings);
    return data;
  }
}

function checkShapes(count: number) {
  if (count > 4096) throw RangeError("A drawing holds up to 4096 shapes.");
}

class Drawing implements Paper {
  shapes = 0;
  layers: (Command[] | Element)[] = [];
  commands: Command[] = [];
  rect(x: number, y: number, width: number, height: number, options: object = {}) {
    if (width <= 0 || height <= 0) return;
    this.commands.push({ ...options, op: "rect", x, y, width, height });
  }
  circle(x: number, y: number, radius: number, options: object = {}) {
    this.rect(x - radius, y - radius, 2 * radius, 2 * radius, { ...options, radius });
  }
  path(d: string, options: object = {}) {
    this.commands.push({ ...options, op: "path", d });
  }
  line(x1: number, y1: number, x2: number, y2: number, { color = "#ffffff", width = 1, ...options }: Parameters<Paper["line"]>[4] = {}) {
    this.path("M" + x1 + " " + y1 + "L" + x2 + " " + y2, { stroke: color, strokeWidth: width, ...options });
  }
  text(value: string | number, x: number, y: number, options: object = {}) {
    this.commands.push({ ...options, op: "text", x, y, text: String(value) });
  }
  checks(x: number, y: number, width: number, height: number, size: number, opacity = 1) {
    if (width <= 0 || height <= 0) return;
    const [light, dark] = host.checks.map(color => gp.fade(color, opacity));
    const bands = (length: number, from: number) => {
      const all: Vector2[] = [];
      for (let at = length / 2 % size + from; at < length; at += 2 * size)
        if (at + size > 0) all.push([Math.max(0, at), Math.min(length, at + size)]);
      return all;
    };
    const stripes: Vector2[][] = [
      ...bands(width, -size).map(([from, to]): Vector2[] => [[from, 0], [to, 0], [to, height], [from, height]]),
      ...bands(height, 0).map(([from, to]): Vector2[] => [[0, from], [width, from], [width, to], [0, to]]),
    ];
    this.rect(x, y, width, height, { fill: light });
    this.path(stripes.map(stripe => gp.trail(stripe.map(([a, b]) => [x + a, y + b]), true)).join(""), { fill: dark });
  }
  image(picture: PictureSource, x: number, y: number, width: number, height: number, { opacity = 1 }: { readonly opacity?: number } = {}) {
    const near = Math.max(1, 64 / Math.max(width, height));
    const [w, h] = [width, height].map(n => Math.max(1, Math.min(1024, Math.round(n * near))));
    this.layers.push(this.commands,
      gp.image(picture, { width: w, height: h }).absolute().left(x).top(y).size(width, height).opacity(opacity));
    this.commands = [];
  }
}

const world = (name: string): unknown => Reflect.get(globalThis, Symbol.for("gemma." + name));
const media = () => world("media") as Media;

function tinted(numbers: ArrayLike<number>, step: number) {
  const { display } = media().light, out = new Uint8Array(4 * numbers.length / step);
  const length = (i: number) => step === 2 ? Math.hypot(numbers[i], numbers[i + 1]) : Math.abs(numbers[i]);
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

interface Small { readonly columns: number; readonly rows: number; readonly pixels: Print }
const shrunk = new WeakMap<Picture, { readonly wanted: string; readonly small: Small }>();
function shrink(image: Picture, columns: number, rows: number) {
  const known = shrunk.get(image), wanted = columns + " " + rows;
  if (known?.wanted === wanted) return known.small;
  const engine = media(), view = engine.view(image);
  if (!view) return null;
  const { width, height, format } = view, close = width < 1.5 * columns && height < 1.5 * rows;
  if (close) [columns, rows] = [width, height];
  let pixels = view.print;
  if (!close || format !== "bgra8") {
    const seen = engine.glance(image), kind = format === "r32f" || format === "rg32f" ? format : "rgba8";
    if (!seen) return null;
    const { data } = engine.shrink({ ...seen, format: kind }, engine.pixelsAs(seen, kind), columns, rows);
    pixels = engine.print(kind === "rgba8" ? data : tinted(data, kind === "rg32f" ? 2 : 1));
  }
  const small = { columns, rows, pixels, ...view.video && { video: true } };
  shrunk.set(image, { wanted, small });
  return small;
}

const gp = Object.freeze({
  linear(from, to, angle = 180) {
    if (!Number.isFinite(angle)) throw TypeError("Expected a finite gradient angle");
    return { from, to, angle: angle % 360 };
  },
  ...marks,
  view({ x = 0, y = 0, width, height }, scale, center = [0, 0]): View {
    const left = x + width / 2 - center[0] * scale, top = y + height / 2 + center[1] * scale;
    return {
      scale, center, matrix: [scale, 0, 0, -scale, left, top],
      at: ([across, up]) => [left + across * scale, top - up * scale],
      from: ([across, down]) => [(across - left) / scale, (top - down) / scale],
    };
  },
  fit(size, room, rim = 0, center?): Frame {
    const sides = "width" in size ? [size.width, size.height] : size, { x = 0, y = 0, width, height } = room;
    const tight = Math.min((width - 2 * rim) / sides[0], (height - 2 * rim) / sides[1]), scale = tight < Infinity ? tight : 1;
    const [w, h] = sides.map(n => Math.max(1, n * scale));
    return { ...gp.view(room, scale, center), box: [x + (width - w) / 2, y + (height - h) / 2, w, h] };
  },
  within: ([across, down], { x = 0, y = 0, width, height }, rim = 0) =>
    [Math.max(x + rim, Math.min(x + width - rim, across)), Math.max(y + rim, Math.min(y + height - rim, down))],
  div: () => new Element().style({ display: "Flex", flex_direction: "Column" }),
  row: () => new Element().flex().itemsCenter(),
  text: (text): Element => new Element({ text: String(text ?? "—") }),
  svg(markup, { width = 212, height = 100 } = {}): Element {
    if (typeof markup !== "string" || !markup.trim()) throw TypeError("Expected inline SVG markup");
    if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
      throw RangeError("SVG dimensions must be integers from 1 to 1024");
    return new Element({ image: { markup, width, height } }).size(width, height);
  },
  image(picture, { width, height }: Size): Element {
    const image = media().forDisplay(picture);
    if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
      throw RangeError("Image dimensions must be integers from 1 to 1024");
    const data = { width, height };
    const drawn = currentCard().prepare(() => {
      const small = shrink(image, Math.min(image.width, 2 * width), Math.min(image.height, 2 * height));
      if (small) Object.assign(data, small);
      return !!small;
    });
    return new Element(drawn ? { image: data as Size & Small } : {}).size(width, height);
  },
  canvas(paint: Painting["paint"], { width, height }: Partial<Size> = {}): Element {
    if (typeof paint !== "function") throw TypeError("Expected a canvas painter");
    if (width !== undefined) dimensionPx(width, "Canvas width");
    if (height !== undefined) dimensionPx(height, "Canvas height");
    const item = new Element().sizeFull();
    item.paint = { w: width, h: height, paint };
    return item;
  },
} satisfies Surfaces);
