import type { Kind, Role, Shape, Table, Variadic } from "../libraries/core/index.ts";
import type { Config, Def, Fail, Group, Labels, Registering, Rule, Shared, Values } from "./types.ts";

interface Port { readonly value?: unknown; readonly held?: boolean; readonly many?: boolean; readonly min?: number; readonly stays?: boolean }
interface Ports<K> { readonly ports: Table<Port & { readonly kind: K }>; readonly roles: Table<Role>; readonly words: Table<string> }
interface Written extends Partial<Pick<Def, "execute" | "connect" | "inFilm" | "remembers" | "everyTick" | "delay" | "speaker" | "drives" | "saves" | "when" | "heavy" | "restart" | "view" | "preview" | "lasts" | "ahead" | "settingsFor" | "window" | "camera" | "actions">> {
  readonly name?: string; readonly description?: string; readonly tags?: readonly string[]; readonly icon?: string; readonly accent?: string; readonly channel?: string; readonly instead?: Table<readonly string[]>;
  readonly config?: Config; readonly inputs?: Config | Def["inputs"]; readonly outputs?: Config | Def["outputs"]; readonly labels?: Partial<Labels> | Def["labels"]; readonly validate?: Table<Shape | string | Rule["asks"]>;
  readonly display?: readonly unknown[] | NonNullable<Def["display"]>; downloads?(): readonly { readonly file: string; readonly size: number }[];
}
interface Saved { readonly members: readonly number[]; readonly next: number }
type Side = "inputs" | "outputs";

export default (api: Shared & Values) => {
  "use strict";
  const { lists, extent, record, exactKeys, mapRecord, snapshot, sentenceOf, sentence, checkedValue, memberOf, bundler } = api, fail: Fail = api.fail;
  const { freezeTree } = lists;
  const definitions = new Map<string, Def>();
  let lastDefinition: Written | null;
  const clearDefinition = () => { lastDefinition = null; };

  function suited(kind: Kind, value: unknown, key: string) {
    try {
      return checkedValue(kind, value, key);
    } catch (error) {
      if (error instanceof TypeError) throw sentenceOf(sentence(key), kind, value);
      throw error;
    }
  }

  const isAsync = (made: unknown) => Object.prototype.toString.call(made) === "[object AsyncFunction]";

  function ruleOf(rule: Shape | string | Rule["asks"], key: string): Rule {
    const path = "validate." + key;
    if (typeof rule !== "function") {
      const kind = shape(rule, path);
      return { kind, asks: (value, name = key) => { suited(kind, value, name); } };
    }
    if (isAsync(rule)) return { waits: true, asks: rule };
    return {
      asks(value) {
        if (rule(value) !== undefined) fail(path, "a rule throws a sentence when it can't use the value, and gives nothing back");
      },
    };
  }

  function validator(defaults: Config, rules: Table<Rule>, locals: ReadonlyMap<string, Kind>) {
    const checks: [key: string, rule: Rule][] = [];
    for (const [key, value] of Object.entries(defaults)) {
      const local = locals.get(key);
      if (local) checks.push([key, ruleOf(local, key)]);
      if (Object.hasOwn(rules, key)) checks.push([key, rules[key]]);
      else if (!local && ["string", "boolean", "number"].includes(typeof value)) checks.push([key, ruleOf(typeof value, key)]);
    }
    return (config: Config) => {
      freezeTree(config);
      for (const [key, { waits, asks }] of checks) if (!waits) asks(config[key]);
      return config;
    };
  }

  function parted(settings: Config, view: readonly string[]) {
    const plain: Record<string, unknown> = {}, seen: Record<string, unknown> = {};
    for (const key of Object.keys(settings)) (view.includes(key) ? seen : plain)[key] = settings[key];
    return [plain, seen] as const;
  }

  function choicesOf(kinds: readonly (readonly [string, Kind | undefined])[], view: readonly string[]) {
    const choices: Record<string, Record<string, string>> = Object.create(null);
    for (const [key, kind] of kinds) for (const { literal } of view.includes(key) ? [] : kind?.union ?? [])
      if (typeof literal === "string") (choices[literal] ??= {})[key] = literal;
    return choices;
  }

  const unreadable = (view: readonly string[]): PropertyDescriptorMap => Object.fromEntries(view.map(key => [key, {
    get() { fail("config." + key, "only the face of the node and its actions can read a setting that is listed in view"); },
  }]));
  const shut = (config: Config, hidden: PropertyDescriptorMap): Config => freezeTree(Object.isFrozen(config) ? config : Object.defineProperties(config, hidden));

  const portOf = (given: Partial<Variadic> | null | undefined, path: string) => given?.variadic && typeof given.value === "function"
    ? { ...snapshot({ ...given, value: null }, path), value: given.value } : snapshot(given, path);

  function declaration<F extends (facts: never) => unknown>(value: F | Config | readonly unknown[], key: string): F {
    if (typeof value === "function") return value as F;
    if (key === "display" && !Array.isArray(value)) fail(key, "expected an array of widgets or a function");
    const data = key === "display" ? snapshot(value, key) : mapRecord(value as Table<Variadic>, key, portOf);
    return (() => data) as unknown as F;
  }

  const definitionKeys = [
    "name", "description", "tags", "icon", "accent", "config", "inputs", "outputs", "labels",
    "validate", "display", "actions", "settingsFor", "execute", "connect", "inFilm", "remembers", "everyTick", "delay", "speaker", "drives", "saves", "downloads", "channel", "when", "heavy", "restart", "lasts", "ahead", "instead", "view", "preview", "window", "camera", "types",
  ];

  function checkKey(key: string) {
    if (definitionKeys.includes(key)) return;
    for (const name of definitionKeys) {
      if (Math.abs(name.length - key.length) > 2) continue;
      let row = Array.from({ length: name.length + 1 }, (_, i) => i);
      for (const letter of key) {
        const next = [row[0] + 1];
        for (let i = 0; i < name.length; i++)
          next.push(Math.min(next[i] + 1, row[i + 1] + 1, row[i] + (letter === name[i] ? 0 : 1)));
        row = next;
      }
      if (row[name.length] <= 2) fail(key, "unknown property. Did you mean " + name + "?");
    }
    fail(key, "unknown node property");
  }

  const defaultIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/>
  </svg>`;

  const waves = ["transmits", "receives"];
  const portForms: Record<Side, readonly string[]> = { inputs: ["input", "variadic"], outputs: ["output"] };

  function splitPorts<K extends Kind | undefined>(declarations: unknown, side: Side, read: (value: unknown, path: string) => K): Ports<K> {
    const ports: Record<string, Port & { readonly kind: K }> = Object.create(null), roles: Record<string, Role> = Object.create(null), words: Record<string, string> = Object.create(null);
    for (const [key, given] of Object.entries(record(declarations, side))) {
      const path = side + "." + key, form = typeof given === "object" && given ? portForms[side].find(form => Object.hasOwn(given, form)) : undefined;
      if (!form) {
        if (Array.isArray(given)) fail(path, `expected a kind or ${side.slice(0, -1)}(…)`);
        ports[key] = { kind: read(given, path) };
        continue;
      }
      const { [form]: raw, value = null, words: told = "", role, min, ...rest } = given as Table<unknown> & Partial<Variadic>, [unknown] = Object.keys(rest), many = form === "variadic";
      if (unknown !== undefined || !many && min !== undefined) fail(path, "unexpected " + (unknown ?? "min"));
      if (typeof told !== "string") fail(path, "expected words that say what it does");
      if (told.trim()) words[key] = told;
      if (role !== undefined) {
        if (side === "outputs") fail(path, "only an input has a role");
        if (!["required", "override", "optional"].includes(role)) fail(path, "role must be required, override or optional");
        roles[key] = role;
      }
      if (min !== undefined && !(Number.isSafeInteger(min) && min >= 0)) fail(path, "min needs a whole number of at least 0");
      const kind = read(raw, path), held = value !== null || !!kind?.union?.some(member => member.literal === null);
      ports[key] = { kind, value, held: side === "inputs" && held, many, min: min ?? 0, stays: many && (held || min !== undefined) };
    }
    return { ports, roles, words };
  }

  const begun = (value: unknown, i: number) => typeof value === "function" ? value(i) : value;

  function inputRoles(ports: object, groups: Table<Group>, locals: Config, stated: Table<Role>, owners: Table<string>, unused: readonly string[]) {
    const roles: Record<string, Role> = Object.create(null);
    for (const key of Object.keys(ports)) {
      const role = unused.includes(key) ? "optional" : stated[key] ?? stated[owners[key]] ?? (locals[key] != null ? "override" : undefined);
      if (role && role !== "required") roles[key] = role;
    }
    for (const key of Object.keys(groups)) if (stated[key] && stated[key] !== "required") roles[key] = stated[key];
    return roles;
  }

  function checkLabels({ title, ...labels }: Partial<Labels>): Labels {
    exactKeys(labels, Object.keys(labels).filter(side => ["inputs", "outputs"].includes(side)), "labels");
    if (title !== undefined && (typeof title !== "string" || !title.trim())) fail("labels.title", "expected a title for the node");
    const side = (side: Side) => mapRecord(labels[side] ?? {}, "labels." + side, (label, path) => {
      if (typeof label !== "function" && (typeof label !== "string" || !label.trim()))
        fail(path, "expected a name to print or a function of the row");
      return label;
    });
    return { title, inputs: side("inputs"), outputs: side("outputs") };
  }

  function labelsOf(labels: Partial<Labels> | Def["labels"]): Def["labels"] {
    if (typeof labels === "function") return facts => checkLabels(record(labels(facts), "labels"));
    const fixed = checkLabels(record(labels, "labels"));
    return () => fixed;
  }

  const rowOf = (name: string, i: number, count: number) => count > 1 ? `${name} ${i + 1}` : name;

  function printLabels(stated: Labels["inputs"], ports: object, groups: Table<Group> = {}) {
    const labels: Record<string, string> = Object.create(null);
    const print = (key: string) => typeof stated[key] === "string" ? stated[key] : sentence(key) || key;
    for (const key of [...Object.keys(ports), ...Object.keys(groups)]) labels[key] = print(key);
    for (const [key, { members }] of Object.entries(groups)) {
      members.forEach((name, i) => {
        const label = stated[key];
        labels[name] = typeof label === "function" ? String(label(i, members.length)) : rowOf(print(key), i, members.length);
      });
    }
    return labels;
  }

  const barred: Table<string> = {
    everyTick: "an async execute runs when something changes and not in every tick",
    speaker: "an async execute can't play a sound. Connect a Speaker node to an output instead",
    drives: "an async execute can't move a control. Connect a node without async to an output, and let that one do it",
    saves: "an async execute has no saver. Connect a Save node to an output instead",
  };

  function register(kind: string, definition: Written, request: Registering) {
    lastDefinition = definition;
    record(definition, "default export");
    for (const key of Object.keys(definition)) checkKey(key);
    const {
      name = kind,
      description = "",
      tags = [],
      icon = defaultIcon,
      accent = "#85bfff",
      config: defaults = {},
      inputs: inputSpec = {},
      outputs: outputSpec = {},
      execute = () => null,
      connect,
      inFilm,
      display: layout,
      remembers = false,
      everyTick = false,
      delay,
      labels = {} as Partial<Labels>,
      speaker = false,
      drives = false,
      saves = false,
      downloads = () => [],
      window,
      camera,
      channel,
      when = {},
      heavy,
      restart = [],
      view = [],
      preview,
      lasts,
      ahead,
      instead = {},
      settingsFor,
    } = definition;
    if (typeof name !== "string" || !name.trim()) fail("name", "expected a non-empty string");
    if (typeof description !== "string") fail("description", "expected a string");
    if (
      typeof icon !== "string" ||
      !/^\s*(?:<\?xml[^>]*>\s*|<!--[\s\S]*?-->\s*)*<svg[\s/>]/.test(icon)
    )
      fail("icon", "expected inline SVG markup");
    if (typeof accent !== "string" || !/^#[0-9a-f]{6}$/i.test(accent))
      fail("accent", "expected #RRGGBB");
    if (!Array.isArray(tags) || !tags.every((tag) => typeof tag === "string" && tag.trim()))
      fail("tags", "expected a list of non-empty strings");
    for (const [flag, value] of Object.entries({ remembers, everyTick, speaker, drives, saves })) if (typeof value !== "boolean") fail(flag, "expected a boolean");
    const downloaded = typeof downloads === "function" ? downloads() : null;
    if (!Array.isArray(downloaded) || !downloaded.every(part => typeof part?.file === "string" && Number.isFinite(part.size))) fail("downloads", "expected a function that gives the file and the size of each part that the node downloads");
    if (window !== undefined && (typeof window?.monitor !== "string" || !["undefined", "function"].includes(typeof window.fit))) fail("window", "expected the name of the setting with the monitor, and fit may be a function that fits the picture");
    if (camera !== undefined && (typeof camera?.name !== "string" || typeof camera.on !== "string" || !["undefined", "function"].includes(typeof camera.fit))) fail("camera", "expected the ports with the name and the switch, and fit may be a function that fits the picture");
    if (lasts !== undefined && typeof lasts !== "string") fail("lasts", "expected the name of a port with seconds");
    if (ahead !== undefined && typeof ahead !== "string") fail("ahead", "expected the name of an input");
    if (!Object.values(mapRecord(instead, "instead", names => names)).every(names => Array.isArray(names) && names.every(name => typeof name === "string"))) fail("instead", 'expected inputs for a setting, such as { file: ["value"] }');
    if (Object.hasOwn(definition, "execute") && typeof definition.execute !== "function")
      fail("execute", "expected a function");
    if (preview !== undefined && typeof preview !== "function") fail("preview", "expected a function");
    if (settingsFor !== undefined && typeof settingsFor !== "function")
      fail("settingsFor", "expected a function that gives the settings for a value, such as ({ value }) => ({ size: value })");
    if (connect !== undefined) {
      if (typeof connect !== "function") fail("connect", "expected a function");
      if (remembers || everyTick || delay !== undefined) fail("connect", "a live connection goes without remembers, everyTick and delay. Keep what you need in a variable inside connect");
    }
    if (inFilm !== undefined && (typeof inFilm !== "function" && inFilm !== true || !connect || !Object.hasOwn(definition, "execute")))
      fail("inFilm", "expected true or a function, on a node with connect and execute");
    const background = isAsync(execute);
    if (background) for (const flag in barred) if ((definition as Table<unknown>)[flag]) fail(flag, barred[flag]);
    if (connect !== undefined && background) fail("connect", "a node with a live connection can't run in the background");
    if (delay !== undefined && (typeof delay !== "string" || !delay))
      fail("delay", "expected the name of an input with seconds");
    if (delay !== undefined && background)
      fail("delay", "an async execute has no fixed delay. Connect a Delay node to an output instead");
    if (!Array.isArray(restart) || !restart.every(port => typeof port === "string")) fail("restart", "expected a list of inputs");
    if (restart.length && !background) fail("restart", "only an async execute can be stopped");
    if (heavy !== undefined) {
      if (!(heavy > 0)) fail("heavy", "expected a number of bytes");
      if (background || remembers || everyTick || connect !== undefined || delay !== undefined || speaker || drives || saves) fail("heavy", "only a plain node can leave the tick when its inputs are heavy");
    }
    const uses = mapRecord(when, "when", (rule, path) => {
      if (typeof rule !== "function") fail(path, "expected a function that says whether it is in use, such as ({ config }) => config.shape === \"Line\"");
      return rule;
    });
    const saved = mapRecord(defaults, "config", snapshot);
    const inputs = declaration<Def["inputs"]>(inputSpec, "inputs");
    const outputs = declaration<Def["outputs"]>(outputSpec, "outputs");
    const locals = new Map<string, Kind>(), declared = typeof inputSpec === "function" ? null : splitPorts(inputs({ config: saved }), "inputs", shape).ports;
    for (const [key, { kind, value, held, many }] of Object.entries(declared ?? {})) {
      if (!held || many) continue;
      if (Object.hasOwn(saved, key)) fail(key, "already declared in config");
      Object.defineProperty(saved, key, { value, enumerable: true });
      locals.set(key, kind);
    }
    const taken = waves.find(wave => Object.hasOwn(saved, wave));
    if (taken) fail(taken, `only a node with channel: "${taken}" has this setting, and it gets it by itself`);
    if (channel !== undefined) {
      if (!waves.includes(channel)) fail("channel", "expected \"transmits\" or \"receives\"");
      saved[channel] = null;
    }
    const display = layout === undefined ? null : declaration<NonNullable<Def["display"]>>(layout, "display");
    const actions = mapRecord(definition.actions ?? {}, "actions", (handler, path) => {
      if (typeof handler !== "function") fail(path, "expected an action handler");
      return handler;
    });
    if (!Array.isArray(view)) fail("view", "expected a list of settings");
    for (const key of view) if (!Object.hasOwn(saved, key) || locals.has(key)) fail("view", "unknown setting " + key);
    const rules: Record<string, Rule> = Object.assign(Object.create(null), mapRecord(definition.validate ?? {}, "validate", (rule, path) => {
      const key = path.slice("validate.".length), port = declared?.[key];
      if (declared && !Object.hasOwn(saved, key) && !(port?.many && port.held))
        fail(path, port ? "this input has no value of its own to check" : "unknown setting");
      return ruleOf(rule, key);
    }));
    const hidden = unreadable(view), [plain, seen] = parted(saved, view), check = validator(plain, rules, locals), sees = validator(seen, rules, locals);
    const validate = (config: Config) => check(shut(config, hidden));
    const config = validate(plain);
    definitions.set(kind, {
      view, hidden, look: sees(seen), sees, preview,
      title: definition.name?.trim() ?? /([^\\/]+)\.\w+$/.exec(request[3] ?? "")?.[1],
      config, inputs, outputs, execute, connect, inFilm, answers: connect !== undefined && Object.hasOwn(definition, "execute"), validate, rules, slow: Object.entries(rules).filter(([, { waits }]) => waits), display, actions, settingsFor, accent, delay, speaker, drives, saves, window, camera, lasts, ahead, open: typeof inputSpec === "function", when: uses,
      labels: labelsOf(labels),
      background, heavy, restart, request, everyTick, remembers,
    });
    return JSON.stringify({
      name: name.trim(),
      name_is_default: definition.name === undefined,
      remembers,
      connected: connect !== undefined,
      speaker,
      drives,
      saves,
      ahead,
      instead,
      camera: camera !== undefined,
      downloads: downloaded.map(({ file, size }) => ({ file, size: Math.round(size) })),
      delay,
      config: saved,
      choices: choicesOf([...locals, ...Object.entries(rules).map(([key, { kind }]) => [key, kind] as const)], view),
      view,
      window: window?.monitor,
      description,
      tags: tags.map((tag) => tag.trim()),
      icon: icon.trim(),
      accent: parseInt(accent.slice(1), 16),
    });
  }

  function recoverPorts() {
    const def = lastDefinition ?? {}, lenient = (value: unknown, path: string) => { try { return shape(value, path); } catch {} };
    const config: Record<string, unknown> = {}, inputs: Record<string, Kind> = {}, outputs: Record<string, Kind> = {}, names: Record<string, readonly string[]> = {};
    try { Object.assign(config, mapRecord(def.config ?? {}, "config", snapshot)); } catch {}
    try {
      const declared = typeof def.inputs === "function" ? def.inputs({ config }) : def.inputs;
      for (const [key, { kind, value, held, many }] of Object.entries(splitPorts(declared, "inputs", lenient).ports)) {
        if (many) names[key] = [];
        if (kind) inputs[key] = kind;
        if (held) try { config[key] = snapshot(many ? begun(value, 0) : value, key); } catch {}
      }
    } catch {}
    try {
      const declared = typeof def.outputs === "function" ? def.outputs({ config, shapes: bundler(names)(inputs), names, connected: [] }) : def.outputs;
      for (const [key, { kind }] of Object.entries(splitPorts(declared, "outputs", lenient).ports)) if (kind) outputs[key] = kind;
    } catch {}
    return JSON.stringify({config, inputs, outputs});
  }

  const scalars: readonly unknown[] = ["number", "boolean", "string"], plain = [...scalars, "sound", "any", "one"];
  const wanted = (shape: Kind) => shape === "one" ? "any" as Kind : shape;

  function shape(value: unknown, path: string, field = false, ancestors?: Set<object>): Kind {
    if (plain.includes(value)) return value as Kind;
    if (typeof value === "string") fail(path, `unknown shape "${value}"`);
    if (typeof value === "function") fail(path, "expected a shape. Did you mean " + value.name + "()?");
    const parts = record(value, path) as Shape;
    ancestors ??= new Set();
    if (ancestors.has(parts)) fail(path, "recursive type");
    ancestors.add(parts);
    const result = compositeShape(parts, path, field, ancestors);
    ancestors.delete(parts);
    return result as Kind;
  }

  function naming(value: Shape, path: string) {
    if (!Object.hasOwn(value, "name")) return [];
    if (typeof value.name !== "string" || !value.name.trim()) fail(path + ".name", "expected a name");
    return ["name"];
  }

  function mediaShape(value: Shape, path: string, ancestors?: Set<object>): Shape {
    if (value.mesh !== undefined) {
      exactKeys(value, ["mesh"], path);
      const mesh = mapRecord(value.mesh, path, (attr, key) => {
        const spec = shape(attr, key, false, ancestors);
        if (
          spec !== "number" &&
          !(spec.items === "number" && Number.isInteger(spec.length) && Number(spec.length) > 0)
        )
          fail(key, "expected a number or a fixed nonempty vector");
        return spec;
      });
      if (!Object.keys(mesh).length) fail(path, "expected mesh attributes");
      return { mesh };
    }
    exactKeys(value, ["texture"], path);
    const options = record(value.texture, path);
    exactKeys(options, ["width", "height"], path);
    for (const field of ["width", "height"]) {
      const v = options[field];
      if (v !== "*") extent(v, path + "." + field, 1);
    }
    return { texture: { ...options } };
  }

  function compositeShape(value: Shape, path: string, field: boolean, ancestors: Set<object>): Shape {
    if (["texture", "mesh"].some((k) => Object.hasOwn(value, k)))
      return mediaShape(value, path, ancestors);
    if (Object.hasOwn(value, "fields")) {
      exactKeys(value, ["fields", ...naming(value, path)], path);
      return {
        ...value,
        fields: mapRecord(value.fields as Table<Kind>, path + ".fields", (item, key) => shape(item, key, true, ancestors)),
      };
    }
    if (Object.hasOwn(value, "optional")) {
      exactKeys(value, ["optional"], path);
      if (!field) fail(path, "optional is only valid on a struct field");
      return { optional: shape(value.optional, path + ".optional", false, ancestors) };
    }
    if (Object.hasOwn(value, "literal")) {
      exactKeys(value, ["literal"], path);
      const v = value.literal;
      if (v !== null && typeof v !== "boolean" && typeof v !== "string" && !Number.isFinite(v)) {
        fail(path, "expected a finite scalar or null literal");
      }
      return { literal: v };
    }
    for (const key of ["tuple", "union"] as const) {
      if (!Object.hasOwn(value, key)) continue;
      exactKeys(value, [key], path);
      if (!Array.isArray(value[key])) fail(path + "." + key, "expected a list of shapes");
      const members = Array.from(value[key], (item, i) =>
        shape(item, path + "." + key + "[" + i + "]", false, ancestors),
      );
      if (key === "tuple") return { tuple: members };
      if (!members.length) fail(path, "expected at least one union member");
      return { union: members.flatMap((member) => member.union ?? [member]) };
    }
    exactKeys(value, ["length", "items", ...value.points === true ? ["points"] : value.vector === true ? ["vector", ...naming(value, path)] : []], path);
    const { length, items } = value;
    if (value.vector && items !== "number") fail(path, "expected numbers in a vector");
    if (length !== "*" && !(length !== undefined && Number.isInteger(length) && length >= 0 && length <= 0xffffffff))
      fail(path, 'expected an array length or "*"');
    const list = listShape(value, length, shape(items, path + ".items", false, ancestors));
    if (value.points && !Object.values(list.items.fields ?? { "": "any" }).every(column))
      fail(path, "expected columns of numbers, vectors, strings or booleans");
    return list;
  }

  const column = (spec: Kind): boolean => scalars.includes(spec) || spec.items === "number" ||
    !!(spec.union ?? (spec.optional && [spec.optional]))?.every(column);
  const listShape = ({ vector, name, points }: Shape, length: Shape["length"], items: Kind) =>
    ({ length, items, ...vector && { vector }, ...name && { name }, ...points && { points } });

  function outOfUse({ when }: Def, declared: object, config: Config, names: readonly string[]) {
    const facts = Object.freeze({ config, connected: Object.freeze([...names]) });
    return Object.entries(when).filter(([key, rule]) => {
      if (!Object.hasOwn(declared, key) && !Object.hasOwn(config, key)) fail("when." + key, "unknown setting or input");
      return !rule(facts);
    }).map(([key]) => key);
  }

  const ruleFor = ({ rules }: Def, key: string, groups: Table<Group>): Rule | undefined => rules[key] ?? rules[Object.keys(groups).find(group => groups[group].members.includes(key)) ?? ""];
  const obeyed = (rule: Rule | undefined, value: unknown, name: string) => {
    if (rule && !rule.waits) rule.asks(freezeTree(value), name);
    return value;
  };

  function resolveInputs(kind: string, overrides: Config, names: readonly string[] = [], savedGroups: Table<Saved> = {}) {
    const def = definitions.get(kind) ?? fail(kind, "unknown node kind");
    const [given, seen] = parted(overrides, def.view), [others, own] = parted(given, Object.keys(def.config));
    def.sees({ ...def.look, ...seen });
    const fixed = def.validate({ ...def.config, ...own });
    const { ports: declared, roles: stated, words } = splitPorts(def.inputs(Object.freeze({ config: fixed })), "inputs", shape);
    const many = Object.keys(declared).filter(key => declared[key].many);
    for (const name of Object.keys(others))
      if (!def.open && !many.some(key => declared[key].held && memberOf(key)(name))) fail(`config.${name}`, "unknown option");
    const ports: Record<string, Kind> = Object.create(null), groups: Record<string, Group> = Object.create(null), locals: Record<string, unknown> = Object.create(null), settings: Record<string, unknown> = {};
    function open(name: string, { kind, value, held }: Port & { readonly kind: Kind }, rule = def.rules[name], called = name) {
      ports[name] = kind;
      if (!held) return;
      if (!Object.hasOwn(fixed, name)) {
        let own = suited(kind, snapshot(value, called), called);
        if (Object.hasOwn(others, name)) try { own = suited(kind, others[name], called); } catch (error) {
          if (!def.open) throw error;
        }
        settings[name] = obeyed(rule, own, called);
      }
      locals[name] = (Object.hasOwn(fixed, name) ? fixed : settings)[name];
    }
    for (const [row, [key, port]] of Object.entries(declared).entries()) {
      if (!port.many) {
        open(key, port);
        continue;
      }
      const path = "inputs." + key, member = memberOf(key), { kind, min = 0, stays } = port;
      if (!key.trim()) fail(path, "expected a name for the group");
      if (Object.keys(declared).some(member)) fail(path, "numbered port name is reserved");
      const place = (name: string) => Number(name.slice(key.length)), saved = stays && Object.hasOwn(savedGroups, key) ? savedGroups[key] : null;
      const known = saved?.members.map(id => key + id) ?? [...Array.from({ length: min }, (_, i) => key + i), ...names, ...stays ? Object.keys(others) : []].filter(member);
      const members = saved ? known : [...new Set(known)].sort((a, b) => place(a) - place(b));
      if (saved && (members.length < min || new Set(members).size !== members.length || saved.next > 0x100000000 || saved.members.some(id => id >= saved.next)))
        fail(path, "invalid saved input identities");
      const role = stated[key] ?? (port.value === null ? "required" : "override");
      groups[key] = { shape: kind, members, row, ...stays && { stays, min }, ...role !== "required" && { role } };
      members.forEach((name, i) => open(name, { ...port, value: begun(port.value, place(name)) }, def.rules[key], rowOf(key, i, members.length)));
    }
    const config = Object.keys(settings).length ? shut({ ...fixed, ...settings }, def.hidden) : fixed;
    const idle = outOfUse(def, declared, config, names);
    if (def.delay !== undefined && ports[def.delay] !== "number")
      fail("delay", "expected a numeric duration input");
    const owners = Object.fromEntries(Object.entries(groups).flatMap(([key, { members }]) => members.map(name => [name, key])));
    const unused = [...idle, ...Object.keys(ports).filter(key => idle.includes(owners[key]))];
    const { title, inputs: printed } = def.labels({ config, connected: names });
    return { config, inputs: ports, variadic: groups, locals, unused, roles: inputRoles(ports, groups, locals, stated, owners, unused),
      labels: { title, inputs: printLabels(printed, ports, groups) }, words: { inputs: words }, outputs: {} };
  }

  function misfits(kind: string, overrides: Config) {
    const { config, validate, inputs, view, look, sees, rules } = definitions.get(kind) ?? fail(kind, "unknown node kind");
    const holds = (keys: readonly string[]) => {
      const [plain, seen] = parted(Object.fromEntries(keys.map((key) => [key, overrides[key]])), view);
      try {
        validate({ ...config, ...plain });
        sees({ ...look, ...seen });
        return true;
      } catch {
        return false;
      }
    };
    const keys = Object.keys(overrides);
    let fit = keys.filter((key) => Object.hasOwn(config, key) || Object.hasOwn(look, key));
    if (!holds(fit)) fit = fit.reduce<string[]>((kept, key) => holds([...kept, key]) ? [...kept, key] : kept, []);
    const others = keys.filter(key => !Object.hasOwn(config, key) && !Object.hasOwn(look, key));
    if (others.length) try {
      const fixed = { ...config, ...Object.fromEntries(fit.map(key => [key, overrides[key]])) };
      const { ports } = splitPorts(inputs(Object.freeze({ config: fixed })), "inputs", shape), many = Object.keys(ports).filter(key => ports[key].many);
      fit = fit.concat(others.filter(key => {
        const of = ports[key] ? key : many.find(name => memberOf(name)(key)) ?? "", port = ports[of];
        try { return port?.held && obeyed(rules[of], suited(port.kind, overrides[key], key), key) !== undefined; } catch { return false; }
      }));
    } catch {}
    return keys.filter((key) => !fit.includes(key));
  }

  function feedbackShape(spec: Kind): Kind {
    if (!spec.union) return spec;
    const unique = new Map<string, Kind>();
    const variable = new Set(spec.union.filter(s => s.items && s.length === "*")
      .map(s => JSON.stringify(s.items)));
    for (const member of spec.union) {
      if (member.literal === null) continue;
      if (member.items && typeof member.length === "number" && variable.has(JSON.stringify(member.items))) continue;
      unique.set(JSON.stringify(member), member);
    }
    const [first, ...others] = unique.values();
    return first ? others.length ? { union: [first, ...others] } as Shape as Kind : first : { literal: null } as Shape as Kind;
  }

  function resolveOutputs({ outputs, hidden }: Def, config: Config, shapes: Config, connected: readonly string[], names: Table<readonly string[]>, feedback = false) {
    const { ports, words } = splitPorts(outputs(Object.freeze({
      config: shut(config, hidden), shapes: freezeTree(bundler(names)(shapes)),
      connected: Object.freeze(connected), names: freezeTree(names),
    })), "outputs", shape);
    const declared = Object.fromEntries(Object.entries(ports).map(([key, { kind }]) => [key, feedback ? feedbackShape(kind) : kind]));
    return [declared, words] as const;
  }

  return {
    definitions, barred, clearDefinition, mediaShape, parted, shut, printLabels, register, recoverPorts, wanted, ruleFor, resolveInputs, misfits, resolveOutputs,
  };
};
