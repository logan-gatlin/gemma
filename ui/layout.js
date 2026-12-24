const { fieldSize, spacing, corners } = host;

function slot({ width, height, grow = false, label }, root) {
  dimensionPx(width, "Slot width");
  dimensionPx(height, "Slot height");
  if (!isElement(root)) throw TypeError("A slot needs a gp element");
  if (typeof grow !== "boolean") throw TypeError("Expected a boolean grow option");
  if (label !== undefined && typeof label !== "string") throw TypeError("Expected a slot label");
  return { type: "surface", width, height, grow, ...(label ? { label } : {}), root: root.build(width, height) };
}

function group(type, children, options = {}) {
  if (!Array.isArray(children)) throw TypeError("Expected an array of widgets");
  if (options === null || typeof options !== "object" || Array.isArray(options))
    throw TypeError("Expected layout options");
  const allowed = ["gap", "align"];
  if (type !== "column") allowed.push("justify");
  const packing = {};
  for (const key of Object.keys(options)) {
    const value = options[key];
    if (!allowed.includes(key)) throw TypeError("Unknown " + type + " option " + key);
    if (key === "align" || key === "justify") {
      if (!["start", "center", "end"].includes(value) && !(key === "justify" && value === "between"))
        throw TypeError("Invalid " + type + " " + key);
    } else if (typeof value === "string" && Object.hasOwn(spacing, value)) {
      packing[key] = spacing[value];
      continue;
    } else if (!Number.isInteger(value) || value < 0 || value > 1024) {
      throw RangeError(key + " must be joined, tight, normal, section or an integer from 0 to 1024");
    }
    packing[key] = value;
  }
  return { type, children, ...packing };
}

const captioned = new Set(["number", "readout", "textLine", "surface", "select", "textEditor"]);

function ports(widget, ends) {
  if (isElement(widget)) return widget.ports(ends);
  if (captioned.has(widget?.type)) widget = { ...widget, label: "" };
  return { ...ends, type: "ports", widget };
}

function legend(label) {
  if (typeof label !== "string" || !label.trim()) throw TypeError("Expected a nonempty legend");
  return { type: "legend", text: label };
}

const given = options => Object.fromEntries(Object.entries(options).filter(([, value]) => value !== undefined));
function named(key) {
  if (typeof key !== "string" || !key) throw TypeError("Expected a binding name");
  return key;
}
function writePath(path) {
  if (!Array.isArray(path) || !path.length || !path.every(step => typeof step === "string" || Number.isInteger(step) && step >= 0))
    throw TypeError("Expected a path of keys and indexes");
  return path.map(step => "/" + String(step).replaceAll("~", "~0").replaceAll("/", "~1")).join("");
}
const rowsOf = (ports, group) => Object.keys(ports).filter(name => name.startsWith(group) && /^\d+$/.test(name.slice(group.length)));
const isPort = of => ["input", "output"].includes(of?.kind) && typeof of.key === "string";
const readPath = path => (path || "").split("/").slice(1).map(step => step.replaceAll("~1", "/").replaceAll("~0", "~"));
const valueAt = (value, path) => readPath(path).reduce((part, step) =>
  part !== null && typeof part === "object" && Object.hasOwn(part, step) ? part[step] : undefined, value);
function replaceAt(value, path, next) {
  const replace = (value, [step, ...rest]) => {
    if (step === undefined) return next;
    const copy = Array.isArray(value) ? [...value, ...Array(Math.max(0, step - value.length)).fill(null)] : { ...value };
    copy[step] = replace(copy[step], rest);
    return copy;
  };
  return replace(value, readPath(path));
}

const numberProfiles = Object.create(null);
function numberRules({ format = "default", unit, from, min, max, step }) {
  if (typeof format !== "string" || !numberProfiles[format]) throw TypeError("Unknown number format " + format);
  const limits = [min, max, step].filter(n => n !== undefined);
  if (![from ?? 0, ...limits].every(Number.isFinite) || min > max || step <= 0)
    throw RangeError("Expected finite limits and a positive step");
  if (step !== undefined && !["default", "integer"].includes(format)) throw TypeError("The number format " + format + " has its own step");
  if (format === "integer" && !limits.every(Number.isSafeInteger)) throw TypeError("Expected whole limits and a whole step");
  return given({ profile: format === "default" ? undefined : format, unit, from, min, max, step });
}

const ui = (() => {
  const ref = kind => key => ({ kind, key: named(key) });
  const bind = type => (key, options = {}) => ({ ...options, type, binding: named(key) });
  return Object.freeze({
    fixed: (width, height, root) => slot({ width, height }, root),
    fill: ({ width = fieldSize.width, height = fieldSize.height, label }, root) =>
      slot({ width, height, grow: true, label }, root),
    field: (root, { label } = {}) => slot({ ...fieldSize, grow: true, label }, root),
    component: (name, props = {}) => ({ type: "component", name, props }),
    set: (binding, value) => ({ type: "set", binding, value }),
    hold: binding => ({ type: "hold", binding }),
    flick: binding => ({ type: "flick", binding }),
    flip: binding => ({ type: "flip", binding }),
    open: (name, panel) => ({ type: "open", name, panel }),
    learn: (binding, wish = {}) => ({ type: "learn", binding, wish }),
    window: (binding, monitor) => ({ type: "window", binding, monitor }),
    device: (binding, of = "sound") => ({ type: "device", binding, of }),
    file(binding, { filters = [] } = {}) {
      const word = /^\w+$/;
      if (!Array.isArray(filters) || !filters.every(([name, extensions]) =>
        typeof name === "string" && extensions?.length && extensions.every(e => word.test(e))))
        throw TypeError("Expected filters such as [\"Images\", [\"png\", \"jpg\"]]");
      return { type: "file", binding, filters };
    },
    folder: binding => ({ type: "folder", binding }),
    remove: input => ({ type: "remove", input }),
    slide(binding, { min = 0, max = 1, ...rules } = {}) {
      if (!(min < max) || !Number.isFinite(max - min)) throw RangeError("Expected a finite range to slide over");
      return { type: "slide", binding, rules: numberRules({ min, max, ...rules }) };
    },
    scrub: (binding, { step = 0.1, ...rules } = {}) => ({ type: "scrub", binding, rules: numberRules({ step, ...rules }) }),
    action: (name, data) => ({ type: "action", name, ...(data === undefined ? {} : { data }) }),
    again: () => ({ type: "action", name: "$gemma.again" }),
    input: ref("input"),
    output: ref("output"),
    number: (key, { path, format, unit, from, min, max, step, ...look } = {}) =>
      ({ ...look, type: "number", binding: named(key), path: path ? writePath(path) : "", rules: numberRules({ format, unit, from, min, max, step }) }),
    readout: (of, look = {}) => ({
      ...look, type: "readout",
      ...(isPort(of) ? { source: of } : { value: of && typeof of === "object" && !Array.isArray(of) ? instruments.caption(of) : of ?? null }),
    }),
    select(key, { options, ...look }) {
      if (!Array.isArray(options) || !options.length || !options.every(option => ["string", "boolean"].includes(typeof option)))
        throw TypeError("Expected a nonempty list of choices");
      return { ...look, type: "select", binding: named(key), options };
    },
    textEditor: bind("textEditor"),
    textLine: (key, { press, hint = press ? "From the project folder" : "", ...look } = {}) => ({ ...look, type: "textLine", binding: named(key), hint, ...(press && { press }) }),
    ports, legend,
    vector: (key, labels, { path = [], from = [], used = labels.length, ...look } = {}) =>
      ports(group("row", labels.map((label, i) => ui.number(key, { ...look, path: [...path, i], from: from[i], label, unused: i >= used })), { gap: "joined" }), { input: key }),
    row: (children, options) => group("row", children, options),
    column: (children, options) => group("column", children, options),
  });
})();

const isColor = shape => shape.name === "color" || !!shape.union?.every(isColor);
function defaultDisplay(context, locals, words) {
  const { config } = context;
  return Object.entries(config).flatMap(([key, value]) => {
    const local = locals.get(key), label = words(key);
    if (local && isColor(local.shape)) return [ui.ports(colors.field(context, key), { input: key })];
    if (local?.components) return [ui.ports(ui.column(value.map((_, i) => ui.ports(ui.number(key, { path: [i] }),
      { input: key + "." + (Array.isArray(local.components) ? local.components[i] : i) })), { gap: "joined" }), { input: key })];
    const options = local?.shape.union?.map(member => member.literal);
    if (options?.every(option => typeof option === "string")) return [ui.select(key, { options, label })];
    if (typeof value === "string") return [ui.textEditor(key, { label })];
    if (typeof value === "number") return [ui.number(key, { label })];
    if (typeof value === "boolean") return [instruments.bank(key, [false, true], { label })];
    return [];
  });
}

function expand(widget, context, depth = 0) {
  if (depth > 32) throw RangeError("UI components are nested too deeply");
  const next = child => expand(child, context, depth + 1);
  if (widget?.type === "component") {
    const build = components[widget.name];
    if (typeof build !== "function") throw TypeError("Unknown UI component " + widget.name);
    return next(build(widget.props, context));
  }
  if (widget?.type === "ports") return { ...widget, widget: next(widget.widget) };
  if (Array.isArray(widget?.children)) return { ...widget, children: widget.children.map(next) };
  return widget;
}

const panes = new Set(["number", "readout", "textLine", "select"]), leastPane = 56;
const roomBeside = (widget, spans) => spans.reduce((sum, span) => sum + span, (widget.gap ?? spacing.normal) * (spans.length - 1));
function spanOf(widget, open = 0) {
  if (widget?.type === "ports") return spanOf(widget.widget, open);
  if (panes.has(widget?.type)) return widget.width ?? open;
  const spans = (widget?.children ?? []).map(child => spanOf(child, open));
  if (widget?.type !== "row") return widget?.width ?? Math.max(0, ...spans);
  return spans.length && spans.every(Boolean) ? roomBeside(widget, spans) : 0;
}
function signOf({ binding, path, rules, width, height = fieldSize.height, sign }, context) {
  const held = instruments.sample(context, binding), value = rules.from ?? (Number.isFinite(held) ? held : valueAt(held, path));
  const color = instruments.inkOf(value, context.ports[binding]?.connected);
  return instruments.painted(width, height, p => sign(p, { value, color })).build(width, height).canvas.commands;
}
function fit(widget, room, context) {
  if (widget?.type === "ports") return { ...widget, widget: fit(widget.widget, room, context) };
  if (panes.has(widget?.type)) {
    const sized = { ...widget, width: widget.width ?? room };
    return widget.type === "number" && widget.sign ? { ...sized, sign: signOf(sized, context) } : sized;
  }
  if (!Array.isArray(widget?.children)) return widget;
  if (widget.type !== "row") return { ...widget, children: widget.children.map(child => fit(child, room, context)) };
  const spans = widget.children.map(child => spanOf(child)), open = spans.filter(span => !span).length;
  const share = Math.floor(2 * (room - roomBeside(widget, spans)) / open) / 2;
  return { ...widget, children: widget.children.map((child, i) => fit(child, spans[i] || Math.max(share, spanOf(child, leastPane)), context)) };
}
function compose(widgets, context, beside = []) {
  const whole = widgets.map(widget => expand(widget, context)), room = Math.max(fieldSize.width, ...[...beside, ...whole].map(widget => spanOf(widget, leastPane)));
  return whole.map(widget => fit(widget, room, context));
}
