const { spacing, corners } = host, fieldSize = { ...host.fieldSize };
function narrower(width, make) {
  const kept = fieldSize.width;
  fieldSize.width = width;
  try { return make(); } finally { fieldSize.width = kept; }
}

function slot({ width, height, grow = false }, root) {
  dimensionPx(width, "Slot width");
  dimensionPx(height, "Slot height");
  if (!isElement(root)) throw TypeError("A slot needs a gp element");
  if (typeof grow !== "boolean") throw TypeError("Expected a boolean grow option");
  return { type: "surface", width, height, grow, root: root.build(width, height) };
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

const panes = new Set(["number", "readout", "textLine", "select"]);

function ports(widget, ends) {
  if (isElement(widget)) return widget.ports(ends);
  if (widget?.type === "ports") return { ...widget, ends: [ends, ...widget.ends] };
  if (panes.has(widget?.type) || widget?.type === "textEditor") widget = { ...widget, label: "" };
  return { type: "ports", ends: [ends], widget };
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
    fill: ({ width = fieldSize.width, height = fieldSize.height }, root) => slot({ width, height, grow: true }, root),
    field: root => slot({ ...fieldSize, grow: true }, root),
    component: (name, props = {}) => ({ type: "component", name, props }),
    set: (binding, value) => ({ type: "set", binding, value }),
    hold: binding => ({ type: "hold", binding }),
    flick: binding => ({ type: "flick", binding }),
    flip: binding => ({ type: "flip", binding }),
    learn: (binding, wish = {}) => ({ type: "learn", binding, wish }),
    window: (binding, monitor) => ({ type: "window", binding, monitor }),
    sign: (binding, { top = 0, height = 34 } = {}) => gp.div().absolute().left(0).right(0).top(top).height(height)
      .cursor("pointer").onPress({ type: "channel", binding: named(binding) }),
    device: (binding, of = "sound") => ({ type: "device", binding, of }),
    file(binding, { filters = [] } = {}) {
      const word = /^\w+$/;
      if (!Array.isArray(filters) || !filters.every(([name, extensions]) =>
        typeof name === "string" && extensions?.length && extensions.every(e => word.test(e))))
        throw TypeError("Expected filters such as [\"Images\", [\"png\", \"jpg\"]]");
      return { type: "file", binding, filters };
    },
    folder: binding => ({ type: "folder", binding }),
    target: (binding, endings) => ({ type: "target", binding, endings }),
    remove: input => ({ type: "remove", input }),
    slide(binding, { min = 0, max = 1, ...rules } = {}) {
      if (!(min < max) || !Number.isFinite(max - min)) throw RangeError("Expected a finite range to slide over");
      return { type: "slide", binding, rules: numberRules({ min, max, ...rules }) };
    },
    scrub: (binding, { step = 0.1, ...rules } = {}) => ({ type: "scrub", binding, rules: numberRules({ step, ...rules }) }),
    action: (name, data) => ({ type: "action", name, ...(data === undefined ? {} : { data }) }),
    again: () => ({ type: "action", name: "$gemma.again" }),
    step: (binding, values, by, from) => ({ type: "action", name: "$gemma.step", data: { binding, values, by, from } }),
    input: ref("input"),
    output: ref("output"),
    number: (key, { path, format, unit, from, min, max, step, ...look } = {}) =>
      ({ ...look, type: "number", binding: named(key), path: path ? writePath(path) : "", rules: numberRules({ format, unit, from, min, max, step }) }),
    readout: (of, look = {}) => ({
      ...look, type: "readout",
      ...(isPort(of) ? { source: of } : { value: of && typeof of === "object" && !Array.isArray(of) ? instruments.caption(of) : of ?? null }),
    }),
    select(key, { options = [false, true], labels, groups = [{ options, labels }], ...look } = {}) {
      const choices = ({ label, options, labels = [] }) => {
        const keys = Array.from(options ?? [], (option, i) => ({ option, print: labels[i] ?? (option === true ? "On" : option === false ? "Off" : option) }));
        if (!keys.length || !keys.every(({ print }) => typeof print === "string")) throw TypeError("Expected a nonempty list of choices");
        return given({ label, keys });
      };
      return { ...look, type: "select", binding: named(key), groups: groups.map(choices) };
    },
    textEditor: bind("textEditor"),
    textLine: (key, { press, hint = press ? "From the project folder" : "", ...look } = {}) => ({ ...look, type: "textLine", binding: named(key), hint, ...(press && { press }) }),
    ports,
    vector: (key, labels, { path = [], from = [], used = labels.length, ...look } = {}) =>
      ports(group("row", labels.map((label, i) => ui.number(key, { ...look, path: [...path, i], from: from[i], label, unused: i >= used })), { gap: "joined" }), { input: key }),
    row: (children, options) => group("row", children, options),
    column: (children, options) => group("column", children, options),
  });
})();

const isColor = shape => shape.name === "color" || !!shape.union?.every(isColor);
function defaultDisplay(context, kindOf, words) {
  const { config, ports } = context;
  return Object.entries(config).flatMap(([key, value]) => {
    const kind = kindOf(key), label = words(key), at = widget => Object.hasOwn(ports, key) ? ui.ports(widget, { input: key }) : widget;
    if (kind && isColor(kind)) return [at(colors.field(context, key, { alpha: colors.seeThrough(ports[key]?.shape ?? kind) }))];
    if (Number.isInteger(kind?.length) && kind.items === "number") return [at(bare(ui.vector(key, value.map((_, i) => "XYZW"[i] ?? String(i)))))];
    const options = kind?.union?.map(member => member.literal);
    if (options?.every(option => typeof option === "string")) return [ui.select(key, { options, label })];
    if (typeof value === "string") return [ui.textLine(key)];
    if (typeof value === "number") return [ui.number(key)];
    if (typeof value === "boolean") return [ui.select(key, { label })];
    return [];
  });
}

function expand(widget, context, words, depth = 0) {
  if (depth > 32) throw RangeError("UI components are nested too deeply");
  const next = child => expand(child, context, words, depth + 1);
  if (widget?.type === "component") {
    const build = components[widget.name];
    if (typeof build !== "function") throw TypeError("Unknown UI component " + widget.name);
    return next(build(widget.props, context));
  }
  if (widget?.type === "ports") return { ...widget, widget: next(widget.widget) };
  if (Array.isArray(widget?.children)) return { ...widget, children: widget.children.map(next) };
  if (widget?.type === "select" && context.ports[widget.binding]) return { ...widget, label: "" };
  if (["number", "textLine"].includes(widget?.type) && widget.label === undefined) return { ...widget, label: context.ports[widget.binding] ? "" : words(widget.binding) };
  return widget;
}

const leastPane = 56, mostPane = 318;
const roomBeside = (widget, spans) => spans.reduce((sum, span) => sum + span, (widget.gap ?? spacing.normal) * (spans.length - 1));
const leastOf = ({ type, label, groups }) => Math.min(mostPane, type === "select" ? Math.max(label ? wordWidth(label) : 0, abreast(groups, atLeast)) : label ? paneFor(label) : 0);
function spanOf(widget, open = 0) {
  if (widget?.type === "ports") return spanOf(widget.widget, open);
  if (panes.has(widget?.type)) return widget.width ?? (open && Math.max(open, leastOf(widget)));
  const spans = (widget?.children ?? []).map(child => spanOf(child, open));
  if (widget?.type !== "row") return widget?.width ?? Math.max(0, ...spans);
  return spans.length && spans.every(Boolean) ? roomBeside(widget, spans) : 0;
}
function signOf({ binding, path, rules, width, height = fieldSize.height, sign }, context) {
  const held = instruments.sample(context, binding), value = rules.from ?? (Number.isFinite(held) ? held : valueAt(held, path));
  const color = instruments.inkOf(value, context.ports[binding]?.connected);
  return instruments.painted(width, height, p => sign(p, { value, color })).build(width, height).canvas.commands;
}
const stacked = widget => widget?.type === "ports" ? stacked(widget.widget) : widget?.type === "column" ? widget.children.flatMap(stacked) : [widget];
const insetOf = (widgets, room) => Math.max(0, ...widgets.flatMap(stacked).map(widget => widget?.type === "select" ? besides(widget, room) : 0));
function fit(widget, room, context, inset = insetOf([widget], room)) {
  if (widget?.type === "ports") return { ...widget, widget: fit(widget.widget, room, context, inset) };
  if (panes.has(widget?.type)) {
    const sized = { ...widget, width: widget.width ?? room };
    if (widget.type === "select" && besides(sized, room) && inset + abreast(widget.groups, inRow) <= sized.width) sized.inset = inset;
    return widget.type === "number" && widget.sign ? { ...sized, sign: signOf(sized, context) } : sized;
  }
  if (!Array.isArray(widget?.children)) return widget;
  if (widget.type !== "row") return { ...widget, children: widget.children.map(child => fit(child, room, context, inset)) };
  const spans = widget.children.map(child => spanOf(child)), open = spans.filter(span => !span).length;
  const share = Math.floor(2 * (room - roomBeside(widget, spans)) / open) / 2;
  return { ...widget, children: widget.children.map((child, i) => fit(child, spans[i] || Math.max(share, spanOf(child, leastPane)), context)) };
}
function compose(whole, context, beside = []) {
  const room = Math.max(fieldSize.width, ...[...beside, ...whole].map(widget => spanOf(widget, leastPane)));
  const inset = insetOf(whole, room);
  return whole.map(widget => fit(widget, room, context, inset));
}

const bare = widget => widget?.type === "ports" ? bare(widget.widget) : widget;
const within = (widgets, [first, ...rest]) => rest.reduce((widget, i) => bare(widget)?.children?.[i], widgets[first]);
function tallOf(widget) {
  const { type, height, gap = spacing.normal, children } = bare(widget);
  if (type === "column") return children.reduce((sum, child) => sum + tallOf(child) + gap, -gap);
  return type === "row" ? Math.max(0, ...children.map(tallOf)) : type === "textEditor" ? Infinity : height ?? fieldSize.height;
}
function alone(widget, { label, room }, narrow, context) {
  const { width, ...own } = bare(widget), inside = panes.has(own.type) && !own.sign;
  if (inside || own.type === "textEditor") return { widget: inside ? fit({ ...own, label }, room, context) : { ...own, label }, left: 0, named: true };
  const left = label && room >= fieldSize.width && tallOf(own) <= 34 ? Math.max(84, Math.ceil(wordWidth(label)) + 12) : 0, rest = room - left;
  const free = widget => widget.sign ? { ...widget, label: "" } : widget;
  const slim = left && narrower(rest, () => {
    const slim = narrow();
    return slim && fit(free(bare(slim)), rest, context);
  });
  if (slim && spanOf(slim) <= rest) return { widget: slim, left, named: true };
  return { widget: fit(free(bare(widget)), room, context), left: 0, named: !label };
}

function partsOf(widgets, { config, labels, groups, words, several, out }) {
  const parts = [], known = new Map();
  const add = (widget, path, ends) => {
    const found = { input: new Set(), binding: new Set(), output: new Set(), learn: new Set() };
    const mark = (kind, key) => typeof key === "string" && key && found[kind].add(key);
    const end = ({ input, output }) => { mark("input", input); mark("output", output); };
    const act = action => mark(action?.type === "learn" ? "learn" : "binding", action?.binding ?? action?.data?.binding);
    const element = ({ anchors = [], press, drag, edit, children = [] }) => {
      anchors.forEach(end);
      [press, drag, edit].forEach(act);
      children.forEach(element);
    };
    const walk = widget => {
      widget.ends?.forEach(end);
      mark("binding", widget.binding);
      if (widget.source) mark(widget.source.kind, widget.source.key);
      if (widget.root) element(widget.root);
      if (widget.widget) walk(widget.widget);
      widget.children?.forEach(walk);
    };
    ends.forEach(end);
    walk(widget);
    const [input, binding, output, learn] = Object.values(found).map(([first]) => first), own = bare(widget), pane = panes.has(own.type);
    if (input !== undefined && Object.hasOwn(groups, input)) return;
    const settings = new Set([...[...found.input].filter(key => Object.hasOwn(config, key)), ...found.binding]), about = input ?? binding;
    const key = input ?? (binding !== undefined ? binding + (own.path ?? "") : output !== undefined ? ">" + output : "screen");
    const times = (known.get(key) ?? 0) + 1;
    known.set(key, times);
    const print = () => {
      if (settings.size > 1) return;
      if (own.label) return own.label;
      if (learn !== undefined) return "";
      if (pane && input === undefined && binding !== undefined && !Object.hasOwn(labels, binding)) return "";
      if (output !== undefined && !(settings.size && (pane || input !== undefined))) return found.output.size === 1 && (pane || several) ? out(output) : undefined;
      if (!settings.size && found.input.size > 1) return;
      if (about !== undefined) return labels[about] ?? words(about);
    };
    parts.push(given({ key: times > 1 ? key + "#" + times : key, path, name: print() }));
  };
  const fed = ends => ends.some(({ input }) => input), strip = child => child.type === "ports" && fed(child.ends);
  const split = (widget, path, ends) => {
    const { type, gap, children } = widget;
    const apart = type === "column" ? gap !== spacing.joined || children.every(strip) : type === "row" && gap === spacing.section;
    if (type === "ports") split(widget.widget, path, [...ends, ...widget.ends]);
    else if (apart && !fed(ends)) children.forEach((child, i) => split(child, [...path, i], []));
    else add(widget, path, ends);
  };
  widgets.forEach((widget, i) => split(widget, [i], []));
  if (parts.length === 1) delete parts[0].name;
  return parts;
}
