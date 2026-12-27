const { fieldSize, spacing, corners } = host;

interface Measure { readonly profile?: string; readonly unit?: string; readonly from?: number; readonly min?: number; readonly max?: number; readonly step?: number; readonly words?: boolean }
interface Shown extends Part { readonly binding?: string; readonly label?: string; readonly unused?: boolean }
interface Surface extends Shown, Slot { readonly type: "surface"; readonly width: number; readonly height: number; readonly grow: boolean; readonly root: Data }
interface Stack extends Shown { readonly type: "row" | "column"; readonly children: readonly Widget[]; readonly gap?: number; readonly align?: string; readonly justify?: string }
interface Ported extends Shown { readonly type: "ports"; readonly ends: readonly Ends[]; readonly widget: Widget }
interface Source { readonly kind: "input" | "output"; readonly key: string }
interface Choice { readonly option: Literal; readonly print: string; readonly wrong?: boolean }
interface Group { readonly label?: string; readonly keys: readonly Choice[] }
type Faced = Omit<Field, "path" | "sign" | keyof Limits>;
interface NumberPane extends Shown, Faced {
  readonly type: "number"; readonly binding: string; readonly path: string; readonly rules: Measure; readonly action?: string; readonly sign?: Field["sign"] | readonly Command[];
}
interface Readout extends Shown, Faced { readonly type: "readout"; readonly source?: Source; readonly value?: unknown }
interface TextLine extends Shown, Pane { readonly type: "textLine"; readonly binding: string; readonly hint: string; readonly press?: Press }
interface Select extends Shown, Pane {
  readonly type: "select"; readonly binding: string; readonly groups: readonly Group[]; readonly from?: Literal; readonly action?: string; readonly pitch?: number; readonly path?: string; readonly whole?: unknown;
  readonly tall?: number; readonly sets?: (option: Literal) => Sets;
}
interface TextEditor extends Shown { readonly type: "textEditor"; readonly binding: string }
type Seat = NumberPane | Readout | TextLine | Select;
type Widget = Surface | Stack | Ported | Seat | TextEditor;
interface Bits extends Shown {
  readonly ends?: readonly Ends[]; readonly path?: string; readonly rules?: Measure; readonly source?: Source; readonly root?: Data; readonly widget?: Widget; readonly children?: readonly Widget[];
}
type Naming = (key: string) => string;

function slot({ width, height, grow = false }: Size & { readonly grow?: boolean }, root: Box): Surface {
  dimensionPx(width, "Slot width");
  dimensionPx(height, "Slot height");
  if (!isElement(root)) throw TypeError("A slot needs a gp element");
  if (typeof grow !== "boolean") throw TypeError("Expected a boolean grow option");
  return { type: "surface", width, height, grow, root: root.build(width, height) };
}

function group(type: Stack["type"], children: readonly Widget[], options: Parameters<Widgets["row"]>[1] = {}): Stack {
  if (!Array.isArray(children)) throw TypeError("Expected an array of widgets");
  if (options === null || typeof options !== "object" || Array.isArray(options))
    throw TypeError("Expected layout options");
  const allowed = ["gap", "align"];
  if (type !== "column") allowed.push("justify");
  const packing: Style = {};
  for (const [key, value] of Object.entries(options)) {
    if (!allowed.includes(key)) throw TypeError("Unknown " + type + " option " + key);
    if (key === "align" || key === "justify") {
      if (!["start", "center", "end"].includes(String(value)) && !(key === "justify" && value === "between"))
        throw TypeError("Invalid " + type + " " + key);
    } else if (typeof value === "string" && Object.hasOwn(spacing, value)) {
      packing[key] = spacing[value];
      continue;
    } else if (typeof value !== "number" || !Number.isInteger(value) || value < 0 || value > 1024) {
      throw RangeError(key + " must be joined, tight, normal, section or an integer from 0 to 1024");
    }
    packing[key] = value;
  }
  return { type, children, ...packing };
}

const panes = new Set(["number", "readout", "textLine", "select"]);
const isPane = (widget: Widget): widget is Seat => panes.has(widget?.type);
const isStack = (widget: Widget): widget is Stack => Array.isArray((widget as Bits | undefined)?.children);

function ports(widget: Element, ends: Ends): Element;
function ports(widget: Widget, ends: Ends): Ported;
function ports(widget: Element | Widget, ends: Ends): Element | Ported {
  if (isElement(widget)) return widget.ports(ends);
  if (widget?.type === "ports") return { ...widget, ends: [ends, ...widget.ends] };
  if (isPane(widget) || widget?.type === "textEditor") widget = { ...widget, label: "" };
  return { type: "ports", ends: [ends], widget };
}

const given = <T extends object>(options: T) => Object.fromEntries(Object.entries(options).filter(([, value]) => value !== undefined)) as T;
function named(key: string) {
  if (typeof key !== "string" || !key) throw TypeError("Expected a binding name");
  return key;
}
function writePath(path: Path) {
  if (!Array.isArray(path) || !path.length || !path.every(step => typeof step === "string" || Number.isInteger(step) && step >= 0))
    throw TypeError("Expected a path of keys and indexes");
  return path.map(step => "/" + String(step).replaceAll("~", "~0").replaceAll("/", "~1")).join("");
}
function portNamed({ ports }: Face, name: string) {
  const own = Object.hasOwn(ports, name) ? ports[name] : undefined;
  if (own && "connected" in own) return own;
  for (const group of Object.values(ports)) if (!("connected" in group)) {
    const port = group.find(port => port.name === name);
    if (port) return port;
  }
}
const portOf = (of: unknown): Source | null => {
  const ends: Table<unknown> = Object(of), kind = (["input", "output"] as const).find(kind => typeof ends[kind] === "string");
  return kind && Object.keys(ends).length === 1 ? { kind, key: String(ends[kind]) } : null;
};
const readPath = (path?: string) => (path || "").split("/").slice(1).map(step => step.replaceAll("~1", "/").replaceAll("~0", "~"));
const valueAt = (value: unknown, path?: string) => readPath(path).reduce((part, step) =>
  part !== null && typeof part === "object" && Object.hasOwn(part, step) ? Reflect.get(part, step) : undefined, value);
function replaceAt(value: unknown, path: string, next: unknown) {
  const replace = (value: unknown, [step, ...rest]: readonly string[]): unknown => {
    if (step === undefined) return next;
    const copy = (Array.isArray(value) ? [...value, ...Array(Math.max(0, Number(step) - value.length)).fill(null)] : { ...value as object }) as Style;
    copy[step] = replace(copy[step], rest);
    return copy;
  };
  return replace(value, readPath(path));
}

interface Written { readonly text: string; readonly edit?: string; readonly unit?: string }
interface Profile {
  readonly hint?: string;
  readonly format: (value: number, options?: Digits) => Written;
  readonly parse: (text: string, current?: number) => number;
  readonly least: (value: number) => number;
}
const numberProfiles: Record<string, Profile> = Object.create(null);
function numberRules({ format = "default", unit, from, min, max, step, words }: Limits & { readonly words?: boolean }): Measure {
  if (typeof format !== "string" || !numberProfiles[format]) throw TypeError("Unknown number format " + format);
  const limits = [min, max, step].filter(n => n !== undefined);
  if (![from ?? 0, ...limits].every(Number.isFinite) || (min ?? -Infinity) > (max ?? Infinity) || (step ?? 1) <= 0)
    throw RangeError("Expected finite limits and a positive step");
  if (format === "integer" && !limits.every(Number.isSafeInteger)) throw TypeError("Expected whole limits and a whole step");
  return given({ profile: format === "default" ? undefined : format, unit, from, min, max, step, words });
}

const members = (kind?: Kind): readonly Kind[] => !kind || kind.literal === null ? [] : kind.optional ? members(kind.optional) : kind.union?.flatMap(members) ?? [kind];
const kindsAt = (kind: Kind | undefined, [step, ...rest]: Path = []): readonly Kind[] => members(kind).flatMap(kind =>
  step === undefined || kind.type === "vector" ? [kind] : kindsAt(kind.fields?.[step] ?? kind.items, rest));
const saidOf = (key: string, path?: Path) => kindsAt(media().kindOf(key), path);
const numeric = (key: string, path?: Path) => saidOf(key, path).find(({ type }) => type === "number" || path && type === "vector");
const textOf = (key: string) => saidOf(key).find(({ type }) => type === "string");
const formatFor = (unit?: string) => unit === "%" ? "percentage" : unit === "s" ? "duration" : undefined;
function ruled({ min, max, step, unit }: Partial<Shape> = {}, own: Limits & { readonly words?: boolean }, base: Limits = {}) {
  const { format = formatFor(own.unit ?? unit), ...rest } = own, timed = format === "percentage" || format === "duration";
  if (timed && ["%", "s"].includes(rest.unit ?? "")) delete rest.unit;
  return numberRules({ ...base, ...given({ min, max, step, ...!timed && { unit }, ...given(rest), format }) });
}
const rulesOf = (key: string, { path, ...own }: Limits & { readonly path?: Path; readonly words?: boolean }, base?: Limits) => ruled(numeric(key, path), own, base);

const printedText = (value: unknown, kind?: Kind) => typeof value === "string" && kind?.address !== undefined ? media().printed(value, !kind.address.endsWith(":")) : value;
const singleAddress = (kind?: Kind) => kind?.address?.endsWith(":") && media().picker(kind.address, kind.save) === "single" ? { options: ["", kind.address], labels: ["Off", "On"] } : undefined;
const endingsOf = (key: string) => media().fileFilters(textOf(key)?.address ?? "");
function chosen(key: string): Press | undefined {
  const { address, save } = textOf(key) ?? {};
  if (!address) return;
  if (address === "/") return ui.folder(key);
  if (!address.endsWith(":")) return save ? ui.target(key) : ui.file(key);
  const of = media().picker(address, save);
  if (of === "channel") return press("channel", { binding: key });
  if (of !== "line" && of !== "single") return ui.device(key);
}

const emptyOf = ({ type, choices }: Press & { readonly choices?: readonly { readonly prefix: string }[] }) =>
  type === "device" ? choices?.[0]?.prefix === "sound:" ? "System default" : "Choose a device" : type === "channel" ? "Choose a channel" : "From the project folder";

const isChoice = (key: { readonly option: Literal; readonly print: Literal }): key is Choice => typeof key.print === "string";
function numberPane(key: string, options: Field & Size): NumberPane & Slot;
function numberPane(key: string, options?: Field): NumberPane;
function numberPane(key: string, { path, format, unit, from, min, max, step, span = numeric(key, path)?.span, ...look }: Field = {}): NumberPane {
  return { ...look, ...span && { span }, type: "number", binding: named(key), path: path ? writePath(path) : "", rules: rulesOf(key, { path, format, unit, from, min, max, step }) };
}
function readout(of: unknown, options: Field & Size): Readout & Slot;
function readout(of: unknown, options?: Field): Readout;
function readout(of: unknown, look: Field = {}): Readout {
  const source = portOf(of);
  return { ...look, type: "readout", ...(source ? { source } : { value: of && typeof of === "object" && !Array.isArray(of) ? instruments.caption(of) : of ?? null }) };
}
function press<T extends string, M extends object>(type: T, more: M) {
  const action = { type, ...more };
  presses.add(action);
  return action;
}
const ui = Object.freeze({
  fixed: (width, height, root): Surface => slot({ width, height }, root),
  fill: ({ width = fieldSize.width, height = fieldSize.height }, root): Surface => slot({ width, height, grow: true }, root),
  field: (root): Surface => slot({ ...fieldSize, grow: true }, root),
  set: (binding, value) => press("set", { binding, value }),
  hold: binding => press("hold", { binding }),
  flick: binding => press("flick", { binding }),
  flip: binding => press("flip", { binding }),
  learn: (binding, wish = {}) => press("learn", { binding, wish }),
  window: (binding, monitor) => press("window", { binding, monitor }),
  sign: (binding, { top = 0 } = {}) => gp.div().absolute().left(0).right(0).top(top).height(34)
    .cursor("pointer").onPress(press("channel", { binding: named(binding) })),
  device(binding, of?: Outlet) {
    const choices = saidOf(binding).flatMap(({ address, save }) => {
      if (!address?.endsWith(":")) return [];
      const kind = media().picker(address, save);
      return kind === "channel" || kind === "line" || kind === "single" ? [] : [{ of: kind, prefix: address }];
    });
    if (!choices.length && of) choices.push({ of, prefix: "" });
    if (!choices.length) throw TypeError("Expected a device address");
    return press("device", { binding, choices });
  },
  file(binding, { filters = endingsOf(binding) } = {}) {
    const word = /^\w+$/;
    if (!Array.isArray(filters) || !filters.every(([name, extensions]: readonly [string, readonly string[]]) =>
      typeof name === "string" && extensions?.length && extensions.every(e => word.test(e))))
      throw TypeError("Expected filters such as [\"Images\", [\"png\", \"jpg\"]]");
    return press("file", { binding, filters });
  },
  folder: binding => press("folder", { binding }),
  target: (binding, endings = endingsOf(binding).flatMap(([, names]) => names)) => press("target", { binding, endings }),
  remove: input => press("remove", { input }),
  slide(binding, own = {}) {
    const rules = rulesOf(binding, own, { min: 0, max: 1 }), { min = NaN, max = NaN } = rules;
    if (!(min < max) || !Number.isFinite(max - min)) throw RangeError("Expected a finite range to slide over");
    return press("slide", { binding, rules });
  },
  scrub: (binding, own = {}) => press("scrub", { binding, rules: rulesOf(binding, own) }),
  action: (name, data?: unknown) => press("action", { name, ...(data === undefined ? {} : { data }) }),
  again: () => press("action", { name: "$gemma.again" }),
  step: (binding, values, by, from) => press("action", { name: "$gemma.step", data: { binding, values, by, from } }),
  number: numberPane,
  readout,
  select(key, { options = choicesOf(key), labels = saidOf(key).find(({ type }) => type === "boolean")?.names, groups = [{ options, labels }], ...look } = {}): Select {
    const choices = ({ label, options, labels = [] }: Choices): Group => {
      const keys = Array.from(options ?? [], (option, i) => ({ option, print: labels[i] ?? (option === true ? "On" : option === false ? "Off" : option) }));
      if (!keys.length || !keys.every(isChoice)) throw TypeError("Expected a nonempty list of choices");
      return given({ label, keys });
    };
    return { ...look, type: "select", binding: named(key), groups: groups.map(choices) };
  },
  textEditor(key, { page, ...options } = {}): TextEditor {
    const { language, help, hint, rows } = textOf(key) ?? {}, sheet = { ...given({ hint, rows }), ...page };
    return { ...given({ language, help }), ...options, ...Object.keys(sheet).length && { page: sheet }, type: "textEditor", binding: named(key) };
  },
  textLine: (key, { press = chosen(key), hint = textOf(key)?.hint ?? (press ? emptyOf(press) : ""), ...look } = {}): TextLine => ({ ...look, type: "textLine", binding: named(key), hint, ...(press && { press }) }),
  ports,
  vector: (key, labels = namesOf(key), { path = [], from = [], used = labels.length, ...look } = {}): Ported =>
    ports(group("row", labels.map((label, i) => ui.number(key, { ...look, path: [...path, i], from: from[i], label, unused: i >= used })), { gap: "joined" }), { input: key }),
  row: (children: readonly Widget[], options?) => group("row", children, options),
  column: (children: readonly Widget[], options?) => group("column", children, options),
} satisfies Widgets);

const choicesOf = (key: string) => {
  const kinds = saidOf(key), options = kinds.map(({ literal }) => literal).filter(literal => literal !== undefined);
  return options.length ? options : kinds.some(({ type }) => type === "boolean") ? [false, true] : [];
};
function namesOf(key: string) {
  const { names, length = 0 } = saidOf(key).find(({ type }) => type === "vector") ?? {};
  return Array.from({ length }, (_, i) => names?.[i] ?? "XYZW"[i] ?? String(i));
}
function settingOf(key: string, value: unknown, context: Face, words: Naming) {
  const kinds = saidOf(key), only = (test: (kind: Kind) => unknown) => kinds.length > 0 && kinds.every(test), label = words(key), port = portNamed(context, key), at = (widget: Widget) => port ? ui.ports(widget, { input: key }) : widget;
  if (only(({ name }) => name === "color")) return at(colors.field(context, key, { alpha: colors.seeThrough(port?.shape ?? media().kindOf(key)) }));
  if (only(({ type }) => type === "vector")) return at(bare(ui.vector(key)));
  if (only(({ literal }) => typeof literal === "string") || typeof value === "boolean") return ui.select(key, { label });
  const text = only(({ type }) => type === "string") ? kinds[0] : undefined;
  const single = singleAddress(text);
  if (single) return ui.select(key, { ...single, label });
  if (text?.rows || text?.language) return at(ui.textEditor(key));
  if (text || typeof value === "string") return ui.textLine(key);
  if (typeof value === "number" || value === null && numeric(key)) return ui.number(key);
}

function expand(widget: Widget, context: Face, words: Naming, depth = 0): Widget {
  if (depth > 32) throw RangeError("Widgets are nested too deeply");
  const next = (child: Widget) => expand(child, context, words, depth + 1);
  if (widget?.type === "ports") return { ...widget, widget: next(widget.widget) };
  if (isStack(widget)) return { ...widget, children: widget.children.map(next) };
  if (widget?.type === "select" && portNamed(context, widget.binding)) return { ...widget, label: "" };
  if ((widget?.type === "number" || widget?.type === "textLine") && widget.label === undefined) return { ...widget, label: portNamed(context, widget.binding) ? "" : words(widget.binding) };
  return widget;
}

const leastPane = 56, mostPane = 318;
const roomBeside = (widget: Stack, spans: Numbers) => spans.reduce((sum, span) => sum + span, (widget.gap ?? spacing.normal) * (spans.length - 1));
const leastOf = (pane: Seat) => {
  const { label } = pane;
  return Math.min(mostPane, pane.type === "select" ? Math.max(label ? wordWidth(label) : 0, abreast(pane.groups, atLeast)) : label ? paneFor(label) : 0);
};
function spanOf(widget: Widget, open = 0): number {
  if (widget?.type === "ports") return spanOf(widget.widget, open);
  if (isPane(widget)) return widget.width ?? (open && Math.max(open + (widget.inset ?? 0), leastOf(widget)));
  const spans = isStack(widget) ? widget.children.map(child => spanOf(child, open)) : [];
  if (widget?.type !== "row") return widget?.width ?? Math.max(0, ...spans);
  return spans.length && spans.every(Boolean) ? roomBeside(widget, spans) : 0;
}
function signOf({ binding, path, rules, height = fieldSize.height }: NumberPane, width: number, sign: NonNullable<Field["sign"]>, context: Face) {
  const held = instruments.sample(context, binding), value = (rules.from ?? (Number.isFinite(held) ? held : valueAt(held, path))) as number;
  const color = inkOf(value, portNamed(context, binding)?.connected);
  return instruments.face(width, height, p => sign(p, { value, color })).build(width, height).canvas?.commands;
}
const stacked = (widget: Widget): readonly Widget[] => widget?.type === "ports" ? stacked(widget.widget) : widget?.type === "column" ? widget.children.flatMap(stacked) : [widget];
const insetOf = (widgets: readonly Widget[], room: number) => Math.max(0, ...widgets.flatMap(stacked).map(widget => widget?.type === "select" ? besides(widget, room) : 0));
function fit(widget: Widget, room: number, context: Face, inset = insetOf([widget], room)): Widget {
  if (widget?.type === "ports") return { ...widget, widget: fit(widget.widget, room, context, inset) };
  if (isPane(widget)) {
    const width = widget.width ?? room, sized = { ...widget, width };
    if (sized.type === "select") return besides(sized, room) && inset + abreast(sized.groups, inRow) <= width ? { ...sized, inset } : sized;
    return sized.type === "number" && typeof sized.sign === "function" ? { ...sized, sign: signOf(sized, width, sized.sign, context) } : sized;
  }
  if (!isStack(widget)) return widget;
  if (widget.type !== "row") return { ...widget, children: widget.children.map(child => fit(child, room, context, inset)) };
  const spans = widget.children.map(child => spanOf(child)), open = spans.filter(span => !span).length;
  const share = Math.floor(2 * (room - roomBeside(widget, spans)) / open) / 2;
  return { ...widget, children: widget.children.map((child, i) => fit(child, spans[i] || Math.max(share, spanOf(child, leastPane)), context)) };
}
function compose(whole: readonly Widget[], context: Face, beside: readonly Widget[] = []) {
  const room = Math.max(fieldSize.width, ...[...beside, ...whole].map(widget => spanOf(widget, leastPane)));
  const inset = insetOf(whole, room);
  return whole.map(widget => fit(widget, room, context, inset));
}

const bare = (widget: Widget): Exclude<Widget, Ported> => widget?.type === "ports" ? bare(widget.widget) : widget;
const within = (widgets: readonly Widget[], [first, ...rest]: Numbers) => rest.reduce((widget, i) => (bare(widget) as Stack).children[i], widgets[first]);
function alone(widget: Widget, room: number, context: Face) {
  const own = bare(widget), free = isPane(own) ? { ...own, label: "", width: undefined } : own.type === "textEditor" ? { ...own, label: "" } : own;
  return { widget: fit(free, room, context), least: spanOf(free, leastPane) };
}

const isDeep = (path?: string) => /\/\d+\//.test(path ?? "");
function marksOf(widget: Widget, ends: readonly Ends[] = []) {
  const set = () => new Set<string>(), found = { input: set(), binding: set(), output: set(), learn: set(), other: set() };
  const mark = (kind: keyof typeof found, key?: string) => typeof key === "string" && key && found[kind].add(key);
  const end = ({ input, output }: Ends) => { mark("input", input); mark("output", output); };
  const act = (action?: Partial<Act>) => {
    const { type, name, data, path, binding = (data as Partial<Act> | null | undefined)?.binding } = action ?? {};
    mark(type === "learn" ? "learn" : "binding", binding);
    if (binding === undefined && type === "action") mark("other", name);
    if (isDeep(path)) mark("other", path);
  };
  const element = ({ anchors = [], press, drag, edit, children = [] }: Data) => {
    anchors.forEach(end);
    [press, drag, edit].forEach(act);
    children.forEach(element);
  };
  const walk = (widget: Bits) => {
    widget.ends?.forEach(end);
    mark("binding", widget.binding);
    if (isDeep(widget.path)) mark("other", widget.path);
    if (widget.source) mark(widget.source.kind, widget.source.key);
    if (widget.root) element(widget.root);
    if (widget.widget) walk(widget.widget);
    widget.children?.forEach(walk);
  };
  ends.forEach(end);
  walk(widget);
  return found;
}

const highestLine = 40;
function heightOf(widget: Widget): number {
  const { type, height = Infinity, children = [] }: Bits = bare(widget);
  if (panes.has(type)) return fieldSize.height;
  return type === "row" ? Math.max(0, ...children.map(heightOf)) : type === "surface" ? height : Infinity;
}
function isLineOf(widget: Widget, key: string, setting: boolean) {
  const { input, binding, other } = marksOf(widget), { path }: Bits = bare(widget), only = (keys: Set<string>) => keys.size === 1 && keys.has(key);
  return !other.size && (setting ? only(binding) && (!input.size || only(input)) : only(input)) && !path && heightOf(widget) <= highestLine;
}
const lineIn = (widgets: readonly Widget[], key: string, setting: boolean): Widget | undefined =>
  widgets.reduce<Widget | undefined>((found, widget) => found ?? (isLineOf(widget, key, setting) ? widget : lineIn((bare(widget) as Bits).children ?? [], key, setting)), undefined);
function loose(widget: Widget): Widget {
  const own = bare(widget), rid = ({ anchors, children, ...part }: Data): Data => ({ ...part, ...(children && { children: children.map(rid) }) });
  if (isStack(own)) return { ...own, children: own.children.map(loose) };
  if (own.type === "surface") return { ...own, root: rid(own.root) };
  const { width, height, size, inset, sign, ...plain } = own as NumberPane;
  return plain;
}
function rulesIn(widgets: readonly Widget[], key: string) {
  const found: Measure[] = [], element = ({ edit, drag, press, children = [] }: Data) => {
    for (const { binding, path, action, rules } of [edit, drag, press].filter(act => act !== undefined)) if (binding === key && !path && !action && rules) found.push(rules);
    children.forEach(element);
  };
  const walk = (widget: Widget) => {
    const { type, binding, path, rules, root, children = [] }: Bits = bare(widget);
    if (type === "number" && binding === key && !path && rules) found.push(rules);
    if (root) element(root);
    children.forEach(walk);
  };
  widgets.forEach(walk);
  return found.find(({ unit }) => unit) ?? found[0];
}
function line(widgets: readonly Widget[], key: string, context: Face, words: Naming) {
  const { config } = context, setting = Object.hasOwn(config, key), plain = () => {
    const own = setting ? settingOf(key, config[key], context, words) : undefined, made = own && bare(own);
    return made?.type === "number" ? { ...made, rules: rulesIn(widgets, key) ?? made.rules } : made ?? ui.readout({ input: key });
  };
  return alone(loose(lineIn(widgets, key, setting) ?? expand(plain(), context, words)), fieldSize.width, context).widget;
}

interface Titled { readonly key: string; readonly path: Numbers; name?: string; readonly sets: readonly string[] }
function partsOf(widgets: readonly Widget[], { config, inputs, labels, groups, words, several, out }: CardFacts) {
  const parts: Titled[] = [], known = new Map<string, number>();
  let drawings = 0;
  const add = (widget: Widget, path: Numbers, ends: readonly Ends[]) => {
    const found = marksOf(widget, ends);
    const [input, binding, output, learn] = Object.values(found).map(([first]) => first), own: Bits = bare(widget), pane = panes.has(own.type);
    if (input !== undefined && Object.hasOwn(groups, input)) return;
    const settings = new Set([...[...found.input].filter(key => Object.hasOwn(config, key)), ...found.binding]), about = input ?? binding;
    const shared = output !== undefined && (Object.hasOwn(inputs, output) || Object.hasOwn(config, output));
    const key = input ?? (binding !== undefined ? binding + (own.path ?? "") : output === undefined ? String(drawings++) : shared ? ">" + output : output);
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
    parts.push(given({ key: times > 1 ? key + "#" + times : key, path, name: print(), sets: [...settings, ...found.learn] }));
  };
  const fed = (ends: readonly Ends[]) => ends.some(({ input }) => input), strip = (child: Widget) => child.type === "ports" && fed(child.ends);
  const split = (widget: Widget, path: Numbers, ends: readonly Ends[]) => {
    const apart = widget.type === "column" ? widget.gap !== spacing.joined || widget.children.every(strip) : widget.type === "row" && widget.gap === spacing.section;
    if (widget.type === "ports") split(widget.widget, path, [...ends, ...widget.ends]);
    else if (isStack(widget) && apart && !fed(ends)) widget.children.forEach((child, i) => split(child, [...path, i], []));
    else add(widget, path, ends);
  };
  widgets.forEach((widget, i) => split(widget, [i], []));
  if (parts.length === 1) delete parts[0].name;
  return parts;
}
