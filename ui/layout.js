const metrics = typeof hostLayout === "undefined"
  ? { width: 212, height: 28, tight: 4, normal: 7, section: 14 }
  : hostLayout;
const fieldSize = Object.freeze({ width: metrics.width, height: metrics.height });
const spacing = Object.freeze({ joined: 0, tight: metrics.tight, normal: metrics.normal, section: metrics.section });

function slot({ width, height, grow = false, label }, root) {
  dimensionPx(width, "Slot width");
  dimensionPx(height, "Slot height");
  if (!isElement(root)) throw TypeError("A slot needs a gp element");
  if (typeof grow !== "boolean") throw TypeError("Expected a boolean grow option");
  if (label !== undefined && typeof label !== "string") throw TypeError("Expected a slot label");
  return { type: "surface", width, height, grow, ...(label ? { label } : {}), root: root.build(width, height) };
}

function axisDrag(type, binding, { min = 0, max = 1, step, reverse = false } = {}) {
  if (
    !Number.isFinite(min) ||
    !Number.isFinite(max) ||
    !(min < max) ||
    !Number.isFinite(max - min) ||
    (step !== undefined && !(Number.isFinite(step) && step > 0))
  )
    throw RangeError("Expected a finite drag range and a positive step");
  return { type, binding, min, max, reverse, ...(step === undefined ? {} : { step }) };
}

function group(type, children, options = {}) {
  if (!Array.isArray(children)) throw TypeError("Expected an array of widgets");
  if (options === null || typeof options !== "object" || Array.isArray(options))
    throw TypeError("Expected layout options");
  const grid = type === "grid";
  const allowed = ["gap", "align"];
  if (type !== "column") allowed.push("justify");
  if (grid) allowed.push("rowGap", "columnGap");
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
  if (!grid) return { type, children, ...packing };
  const columns = children[0]?.length;
  if (!columns || children.some(row => !Array.isArray(row) || row.length !== columns))
    throw TypeError("A grid needs equal, nonempty rows");
  return { type, columns, children: children.flat(), ...packing };
}

function ports(widget, ends) {
  if (isElement(widget)) return widget.ports(ends);
  const wrap = (widget, location, at) => ({
    ...location, ...(at === undefined ? {} : { at }), type: "ports", widget,
  });
  const guides = widget?.guides;
  if (!guides || ends?.at !== undefined) return wrap(widget, ends);
  const { output, ...incoming } = ends, { input } = incoming;
  const at = input !== undefined ? guides.input : guides.output;
  if (input !== undefined && output !== undefined && guides.input !== guides.output) {
    return wrap(wrap(widget, incoming, at), { output }, guides.output);
  }
  return wrap(widget, ends, at);
}

function legend(label) {
  if (typeof label !== "string" || !label.trim()) throw TypeError("Expected a nonempty legend");
  return { type: "text", text: label, legend: true };
}

function terminals(face, { inputs = {}, outputs = {} } = {}) {
  const side = (names, end) => {
    if (!names || typeof names !== "object" || Array.isArray(names))
      throw TypeError("Expected terminal names and labels");
    const labels = Object.entries(names).map(([key, label]) => ports(legend(label), { [end]: key }));
    return labels.length ? group("column", labels, { align: end === "input" ? "start" : "end" }) : null;
  };
  const left = side(inputs, "input"), right = side(outputs, "output");
  if (!left && !right) throw TypeError("Expected at least one terminal");
  const row = group("row", [left, face, right].filter(Boolean));
  if (left && right) row.balanced = true;
  return row;
}

const writePath = path => path.map(step => "/" + String(step).replaceAll("~", "~0").replaceAll("/", "~1")).join("");
const readPath = path => (path || "").split("/").slice(1).map(step => step.replaceAll("~1", "/").replaceAll("~0", "~"));
const valueAt = (value, path) => readPath(path).reduce((part, step) =>
  part !== null && typeof part === "object" && Object.hasOwn(part, step) ? part[step] : undefined, value);
function replaceAt(value, path, next) {
  const replace = (value, [step, ...rest]) => {
    if (step === undefined) return next;
    const copy = Array.isArray(value) ? [...value] : { ...value };
    copy[step] = replace(copy[step], rest);
    return copy;
  };
  return replace(value, readPath(path));
}

const numberProfiles = Object.create(null);

const ui = (() => {
  const ref = kind => key => {
    if (typeof key !== "string" || !key) throw TypeError("Expected a binding name");
    return { kind, key };
  };
  const bind = ref("config");
  const edit =
    type =>
    (target, options = {}) => {
      const source = typeof target === "string" ? bind(target) : target;
      if (!["input", "config"].includes(source.kind)) throw TypeError("Cannot edit an output");
      if (type === "textEditor" && options.language === "wgsl" && typeof hostWgsl === "undefined")
        options = { label: options.label };
      if (options.format !== undefined) {
        if (options.profile !== undefined) throw TypeError("Supply one number format");
        const { format, ...rest } = options;
        options = { ...rest, profile: format };
      }
      if (type === "number" && options.profile === "integer") return edit("integer")(target, options);
      const { min, max, step } = options;
      if ("profile" in options) {
        const profile = numberProfiles[options.profile];
        if (!["number", "integer"].includes(type) || typeof options.profile !== "string" ||
            !["format", "parse", "step", "scrub"].every(key => typeof profile?.[key] === "function"))
          throw TypeError("Invalid number profile " + options.profile);
        if (step !== undefined && !["default","integer","scientific"].includes(options.profile)) throw TypeError("A number profile supplies its own step");
      }
      if ("nullable" in options && (type !== "item" || typeof options.nullable !== "boolean"))
        throw TypeError("Expected a boolean nullable option on a list item");
      if ("precise" in options && (!["number", "integer"].includes(type) || typeof options.precise !== "boolean"))
        throw TypeError("Expected a boolean precise option on a number");
      if (options.path !== undefined) {
        if (type !== "number" || !Array.isArray(options.path) || !options.path.length ||
            !options.path.every(step => typeof step === "string" || (Number.isInteger(step) && step >= 0)))
          throw TypeError("Expected a path of keys and indexes to a number");
        if (source.kind !== "config") throw TypeError("A number inside a setting has no input");
        options = { ...options, path: writePath(options.path) };
      }
      if ("compact" in options && typeof options.compact !== "boolean")
        throw TypeError("Expected a boolean compact option");
      if ("standalone" in options && (typeof options.standalone !== "boolean" ||
          (options.standalone && !["number", "integer"].includes(type))))
        throw TypeError("Standalone registers require a number or integer");
      if (options.compact && !["number", "integer", "slider", "item", "length"].includes(type))
        throw TypeError("Compact layout is unavailable for " + type);
      if (options.compact && options.standalone)
        throw TypeError("A compact field cannot also be standalone");
      for (const n of [min, max, step]) {
        if (n !== undefined && !Number.isFinite(n)) throw TypeError("Expected a finite limit");
      }
      if (min > max || step <= 0) throw RangeError("Invalid control bounds or step");
      if (type === "integer" && [min, max, step].some(n => n !== undefined && !Number.isSafeInteger(n))) {
        throw TypeError("Expected integer bounds and step");
      }
      if (
        type === "length" &&
        [min, max].some(n => n !== undefined && (!Number.isSafeInteger(n) || n < 0 || n > 0xffffffff))
      )
        throw RangeError("Expected non-negative integer list lengths up to 4294967295");
      if (type === "slider" && !(min < max)) throw RangeError("Slider requires min < max");
      if (
        type === "select" &&
        (!Array.isArray(options.options) ||
          !options.options.length ||
          !options.options.every(x => typeof x === "string"))
      ) {
        throw TypeError("Expected a nonempty list of choices");
      }
      return { ...options, type, binding: source.key };
    };
  const preview =
    type =>
    (source, options = {}) => {
      if (type === "readout" && "compact" in options && typeof options.compact !== "boolean")
        throw TypeError("Expected a boolean compact option");
      return { ...options, type, source };
    };
  return Object.freeze({
    slot,
    fixed: (width, height, root) => slot({ width, height }, root),
    fill: ({ width = fieldSize.width, height = fieldSize.height, label }, root) =>
      slot({ width, height, grow: true, label }, root),
    field: (root, { label } = {}) => slot({ ...fieldSize, grow: true, label }, root),
    component: (name, props = {}) => ({ type: "component", name, props }),
    set: (binding, value) => ({ type: "set", binding, value }),
    hold: binding => ({ type: "hold", binding }),
    flick: binding => ({ type: "flick", binding }),
    flip: binding => ({ type: "flip", binding }),
    increment: binding => ({ type: "increment", binding }),
    file(binding, { title = "Choose a file", filters = [] } = {}) {
      const word = /^\w+$/;
      if (typeof title !== "string" || !Array.isArray(filters) || !filters.every(([name, extensions]) =>
        typeof name === "string" && extensions?.length && extensions.every(e => word.test(e))))
        throw TypeError("Expected a title and filters such as [\"Images\", [\"png\", \"jpg\"]]");
      return { type: "file", binding, title, filters };
    },
    dragX: (binding, options) => axisDrag("dragX", binding, options),
    dragY: (binding, options) => axisDrag("dragY", binding, options),
    scrub(binding, { min, max, step = 0.1 } = {}) {
      if (![min, max].every(n => n === undefined || Number.isFinite(n)) ||
          min > max || !Number.isFinite(step) || step <= 0)
        throw RangeError("Expected finite scrub bounds and a positive step");
      return { type: "scrub", binding, step, ...(min == null ? {} : { min }), ...(max == null ? {} : { max }) };
    },
    action: (name, data) => ({ type: "action", name, ...(data === undefined ? {} : { data }) }),
    bind,
    input: ref("input"),
    output: ref("output"),
    number: edit("number"),
    item: edit("item"),
    length: edit("length"),
    readout: preview("readout"),
    integer: edit("integer"),
    slider: edit("slider"),
    toggle: edit("toggle"),
    button: edit("button"),
    select: edit("select"),
    vectorEditor: edit("vectorEditor"),
    weights: (target, inputs) => edit("weights")(target, { inputs }),
    textEditor: edit("textEditor"),
    colorEditor: edit("colorEditor"),
    directionEditor: edit("directionEditor"),
    angleEditor: edit("angleEditor"),
    color: preview("color"),
    direction: preview("direction"),
    vector: preview("vector"),
    plot: preview("plot"),
    svg(markup, { width = 212, height = 100 } = {}) {
      if (typeof markup !== "string" || !markup.trim()) throw TypeError("Expected inline SVG markup");
      if (![width, height].every(n => Number.isInteger(n) && n >= 1 && n <= 1024))
        throw RangeError("SVG dimensions must be integers from 1 to 1024");
      return { type: "svg", markup, width, height };
    },
    curve(sample, { labels, color = "#78baff", limit = 1 }) {
      if (!Array.isArray(labels) || labels.length < 2) throw TypeError("Expected at least two labels");
      if (!Number.isFinite(limit) || limit <= 0) throw RangeError("Expected a positive curve limit");
      const escape = s => String(s).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;");
      const x = t => 18 + 176 * t;
      const path = [];
      let move = true;
      for (let i = 0; i <= 256; i++) {
        const t = i / 256;
        const y = sample(t);
        if (!Number.isFinite(y)) {
          move = true;
          continue;
        }
        path.push(`${move ? "M" : "L"}${x(t)} ${(42 - (29 * y) / limit).toFixed(2)}`);
        move = false;
      }
      return ui.svg(`<svg viewBox="0 0 212 100">
      <rect width="212" height="100" rx="${nodeCorners.display}" fill="#14181f"/>
      <path d="M18 13H194 M18 71H194" stroke="#293341"/>
      <path d="M18 42H194" stroke="#526377"/>
      <g font-family="Noto Sans, sans-serif" font-size="11" text-anchor="middle" fill="#b3bfd0">
        ${labels
          .map((label, i) => {
            const t = i / (labels.length - 1);
            const gap = !Number.isFinite(sample(t));
            return `<path d="M${x(t)} 10V75" ${gap ? 'stroke="#77859a" stroke-dasharray="3 3"' : 'stroke="#303b49"'}/>
            <text x="${x(t)}" y="91">${escape(label)}</text>`;
          })
          .join("")}
      </g>
      <clipPath id="plot"><rect x="16" y="10" width="180" height="64"/></clipPath>
      <path d="${path.join(" ")}" clip-path="url(#plot)" fill="none" stroke="${escape(color)}"
        stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>
    </svg>`);
    },
    text: text => ({ type: "text", text: String(text) }),
    labelValue: (label, value) => ({
      type: "labelValue",
      label: String(label),
      value: String(value ?? "—"),
      ...(typeof value === "number" ? { formatted: formatNumber("default", value).text } : {}),
    }),
    ports, legend, terminals,
    row: (children, options) => group("row", children, options),
    column: (children, options) => group("column", children, options),
    grid: (rows, options) => group("grid", rows, options),
    details: (children, options = {}) => ({
      id: options.id ?? options.label ?? JSON.stringify(children.map(c => c.binding ?? c.type)),
      ...options,
      type: "details",
      children,
    }),
  });
})();

function defaultDisplay({ config }, locals) {
  return Object.entries(config).flatMap(([key, value]) => {
    const local = locals.get(key);
    if (local?.components) return [local.rgb ? ui.colorEditor(key) : ui.vectorEditor(key)];
    const options = local?.shape.union?.map(member => member.literal);
    if (options?.every(option => typeof option === "string")) return [ui.select(key, { options })];
    if (typeof value === "string") return [ui.textEditor(key)];
    if (typeof value === "number") return [ui.number(key)];
    if (typeof value === "boolean") return [ui.toggle(key)];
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
