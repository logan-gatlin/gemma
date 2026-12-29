import { fileFilters, literal } from "../libraries/core/internal.ts";
import type { Kind, Shape, Table } from "../libraries/core/index.ts";
import type { Check, Config, Def, Facts, Fail, FileSlot, Group, Known, Ports, Read, Refused, Registering, Role, Row, Shared, Slot, Step, Values, Verdict } from "./types.ts";

type Form = "setting" | "input" | "output";
interface Now {
  readonly ports: Ports; readonly slots: Table<Slot>; readonly order: readonly string[]; readonly groups: Table<Group>; readonly unused: readonly string[]; readonly stray: readonly string[]; readonly refused: Table<Refused>;
  readonly config: Config; readonly values: Config; readonly locals: Config; readonly wants: Table<Kind>; readonly facts: Facts; judge(name: string, value: unknown): Verdict | null;
}
type Written = Partial<Omit<Def, "name" | "receiver">> & {
  readonly name?: string | Def["name"]; readonly description?: string; readonly tags?: readonly string[]; readonly icon?: string;
  readonly settings?: Config | ((values: Config) => Config); readonly inputs?: Config | ((values: Config) => Config); readonly outputs?: Config | ((values: Config) => Config);
};
interface Inner { readonly plays?: Def["plays"]; readonly saves?: boolean; readonly ahead?: string; readonly instead?: Table<readonly string[]>; readonly starts?: string; downloads?(): Def["assets"]; readonly whole?: Def["whole"] }

export default (api: Shared & Values & { picker: ReturnType<Shared["make"]["schemes"]>["picker"]; onAir(name: string): Kind | undefined }) => {
  "use strict";
  const { core, lists, watch, atKey: own, record, exactKeys, mapRecord, snapshot, sameValue, sentenceOf, sentence, checkedValue, named, mediaIn, limited, memberOf, trace, troubleOf, sure = false } = api, fail: Fail = api.fail;
  const { freezeTree, dictionary: table } = lists;
  const definitions = new Map<string, Def>(), inner = Symbol.for("gemma.inner");
  let lastDefinition: Pick<Written, "settings" | "inputs" | "outputs"> & { receiver: object } | null;
  const clearDefinition = () => { lastDefinition = null; };

  function suited(kind: Kind, value: unknown, key: string) {
    let fits;
    try {
      fits = freezeTree(limited(kind, checkedValue(kind, value, key)));
    } catch (error) {
      if (error instanceof TypeError) throw sentenceOf(sentence(key), kind, value);
      throw error;
    }
    if (mediaIn(fits)) fail(key, "an image, a mesh, a sound or a long list only travels on cables");
    return fits;
  }

  const isAsync = (made: unknown) => Object.prototype.toString.call(made) === "[object AsyncFunction]";

  function checkOf(check: unknown, path: string): Check | undefined {
    if (check === undefined) return;
    if (typeof check !== "function") return fail(path, "expected a function that throws a sentence for a wrong value");
    if (isAsync(check)) return { waits: true, asks: value => check(value) };
    return { waits: false, asks(value) {
      if (check(value) !== undefined) fail(path, "a check throws a sentence when it can't use the value, and gives nothing back");
    } };
  }

  const defaultIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/>
  </svg>`;


  function bare(kind: Kind): Kind {
    const { min, max, step, unit, span, names, rows, language, hint, help, address, save, ...rest } = kind, { items, optional, fields, mesh, union } = rest;
    if (address !== undefined) return { ...rest, type: "address" };
    return { ...rest, ...items && { items: bare(items) }, ...optional && { optional: bare(optional) }, ...fields && { fields: mapRecord(fields, "fields", bare) }, ...mesh && { mesh: mapRecord(mesh, "mesh", bare) }, ...union && { union: union.map(bare) } };
  }

  const ANY = core.any(), ONE = { type: "one" as string } as Kind;
  const taken = (kind: Kind): Kind => ![kind, ...kind.union ?? []].some(({ type }) => type === "any") ? bare(kind) : kind.union?.some(({ type }) => type === "array" || type === "points") ? ANY : ONE;

  function slotOf(given: Config, form: Form, path: string): Slot {
    const { [form]: raw, words = "", label } = given;
    const { value = null, check } = form === "output" ? {} : given;
    if (typeof words !== "string") fail(path, "expected words that say what it does");
    if (label !== undefined && (typeof label !== "string" || !label.trim())) fail(path, "expected a label to print");
    const type = raw === undefined ? ANY : shape(raw, path, form !== "output"), free = type.type === "optional", inner = type.optional ?? type;
    const first = value === null ? null : suited(inner, snapshot(value, path), path);
    const written = (free ? (raw as Kind).optional : raw) as Kind | undefined;
    return { kind: inner, written, value: first, words: words.trim(), label: label as string | undefined, free, held: form !== "output" && (form === "setting" || free || first !== null), check: checkOf(check, path + ".check") };
  }

  const made = new Set<unknown>(Object.values(core));
  function descriptor(value: unknown, form: Form): Config {
    if (value && typeof value === "object") {
      if (form in value) return value as Config;
      const { type } = value as Shape;
      if (Object.hasOwn(options, type)) {
        const fields = options[type].filter(key => key in value);
        return { [form]: { type, ...Object.fromEntries(fields.map(key => [key, Reflect.get(value, key)])) } };
      }
    }
    return { [form]: value };
  }

  function portsOf<T>(declared: unknown, form: Form, read: (given: Config, form: Form, path: string) => T): Record<string, T | ((i: number, count: number) => T)> {
    const side = form + "s";
    return Object.fromEntries(Object.entries(record(declared, side)).filter(([, given]) => form === "output" ? given !== false : given !== undefined && given !== null && given !== false).map(([key, given]) => {
      const path = side + "." + key;
      if (form !== "setting" && key.startsWith(">")) fail(path, "the name of a port can't begin with >");
      if (key === "error") fail(path, "a port or setting can't be called error. That is where a node says what is wrong");
      if (Array.isArray(given)) fail(path, `expected a type or ${form}(…)`);
      const one = (value: unknown) => read(descriptor(value, form), form, path);
      if (typeof given !== "function") return [key, one(given)];
      if (made.has(given)) fail(path, "expected a type. Did you mean " + given.name + "()?");
      if (form !== "input") fail(path, "only a group of inputs grows");
      if (!key.trim()) fail(path, "expected a name for the group");
      return [key, (i, count) => one(given(i, count))];
    }));
  }

  let asked: Facts | null = null;
  let declaringValues: Config | undefined;
  function call<T>(receiver: object, fn: (values: Config) => T, values: Config, form?: Form) {
    if (form === "setting") return fn.call(receiver, values);
    const outer = declaringValues;
    declaringValues = values;
    try {
      return fn.call(receiver, values);
    } finally {
      declaringValues = outer;
    }
  }

  function within<T>(facts: Facts, run: () => T): T {
    const outer = asked;
    asked = facts;
    try {
      return run();
    } finally {
      asked = outer;
    }
  }

  function typeOf(name: string): Kind | Table<Kind | undefined> | undefined {
    const { types, def: { names }, read }: Facts = asked ?? watch.node?.step ?? fail("typeOf", "only the functions of a node can ask for a type");
    read?.add(name);
    if (Object.hasOwn(types, name)) {
      if (!asked && watch.node?.display && !watch.node.step.wired.has(name)) return;
      return types[name].literal === null ? undefined : asked?.trial?.[name] ?? named(types[name]);
    }
    if (name.startsWith("channel:")) return api.onAir(name);
    if (Object.hasOwn(names, name)) return freezeTree(Object.fromEntries(names[name].map(key => [key, typeOf(key) as Kind | undefined])));
  }

  const plugged = (name: string) => asked ? !!asked.plugs?.includes(name) : !!watch.node?.step.wired.has(name);

  function kindOf(key: string): Kind | undefined {
    const step = watch.node?.step;
    return step && (own(step.slots, key)?.kind ?? own(step.outputs, key));
  }

  const vague = ({ type, optional, union }: Kind): boolean => type === "any" || !!(optional && vague(optional)) || !!union?.some(vague);
  function saidKind(step: Step, key: string, output: boolean): Kind | undefined {
    const { slots, shapes, outputs, def, types, config } = step;
    if (!output) return own(slots, key) && !vague(slots[key].kind) ? slots[key].kind : own(shapes, key) ?? own(slots, key)?.kind;
    const said = step.looks ??= mapRecord(within({ types, def }, () => def.declares.outputs(freezeTree(config))), "outputs", ({ kind }: Slot) => kind);
    return own(said, key) && !vague(said[key]) ? said[key] : own(outputs, key);
  }

  const hole: object = new Proxy(() => hole, { get: (_, key) => key === Symbol.toPrimitive ? () => NaN : key === Symbol.iterator ? [][Symbol.iterator].bind([]) : hole });
  function told(values: Config, read: Set<string>, unknown?: object): Config {
    return new Proxy(values, {
      get(values, key) {
        if (typeof key === "string") read.add(key);
        return Object.hasOwn(values, key) ? Reflect.get(values, key) : unknown;
      },
    });
  }

  function ask({ settings, inputs }: Def["declares"], values: Config, read: Read, unknown?: object): Ports {
    const own = settings(told(values, read.values, unknown)), firsts = Object.fromEntries(Object.entries(own).map(([key, { value }]) => [key, value]));
    return { settings: own, inputs: inputs(told({ ...firsts, ...values }, read.values, unknown)) };
  }

  function declared(def: Def, saved: Config = {}, names: readonly string[] = [], given: Table<Kind> = {}): Now {
    let ports = def.first, values: Config = table(), facts: Facts = { types: given, def: { names: {} } };
    const { heard } = def;
    for (let turn = 0; ; turn++) {
      const now = within({ ...facts, read: heard.types, plugs: names }, () => {
        if (turn) ports = ask(def.declares, values, heard);
        const about = (name: string) => [[...heard.values].filter(key => key !== name).map(key => values[key] ?? null), [...heard.types].map(key => typeOf(key) ?? null)];
        return settle(def, ports, saved, names, given, (name, check, value) => within({ ...facts, read: heard.types }, () => judge(def, about(name), name, check, value)));
      });
      const same = [...heard.values].every(key => sameValue(values[key], now.values[key])) && [...heard.types].every(name => sameValue(within(facts, () => typeOf(name)), within(now.facts, () => typeOf(name))));
      if (turn > 7 || (turn || !def.open) && same) return now;
      ({ values, facts } = now);
    }
  }

  const doubts = new Set<Promise<void>>();
  let news = false;
  const doubtful = () => doubts.size > 0;
  function judged() {
    const told = news;
    news = false;
    return [doubtful(), told];
  }

  function judge({ verdicts }: Def, about: unknown, name: string, { waits, asks }: Check, value: unknown): Verdict {
    const key = waits ? JSON.stringify([about, name, value]) : "", known = verdicts.get(key);
    if (known) return known;
    const refusal = (error: unknown) => ({ message: trace(error), place: troubleOf(error).place });
    const tell = (verdict: Verdict) => {
      if (verdicts.size === MOST) for (const [oldest] of verdicts) if (verdicts.size === MOST) verdicts.delete(oldest);
      if (waits) verdicts.set(key, verdict);
      return verdict;
    };
    try {
      const answer = asks(value);
      if (!waits) return true;
      const doubt = (answer as Promise<unknown>).then(() => { tell(true); }, error => {
        news = true;
        tell(refusal(error));
      }).finally(() => { doubts.delete(doubt); });
      doubts.add(doubt);
      return tell("late");
    } catch (error) {
      return tell(refusal(error));
    }
  }

  const optionsOf = ({ type, union = [] }: Kind) => type === "boolean" ? [true, false] : union.every(({ literal }) => literal !== undefined) ? union.map(({ literal }) => literal) : [];

  function explored(def: Def): Known {
    const found: Record<keyof Ports, Record<string, Slot | Row>> = { settings: table(), inputs: table() }, order: Record<keyof Ports, string[]> = { settings: [], inputs: [] };
    const seen = new Set<string>(), queue: { readonly saved: Config; readonly types: Table<Kind> }[] = [];
    const add = (saved: Config, types: Table<Kind>) => {
      const key = JSON.stringify([saved, Object.keys(types)]);
      if (seen.size < 64 && !seen.has(key)) seen.add(key), queue.push({ saved, types });
    };
    add({}, {});
    for (const { saved, types } of queue) try {
      const { ports, slots } = declared(def, saved, Object.keys(types), types);
      for (const side of ["settings", "inputs"] as const) {
        let at = 0;
        for (const [key, port] of Object.entries(ports[side])) {
          if (!Object.hasOwn(found[side], key)) found[side][key] = port, order[side].splice(at, 0, key);
          at = order[side].indexOf(key) + 1;
        }
      }
      for (const key of def.heard.values) if (Object.hasOwn(slots, key)) for (const option of optionsOf(slots[key].kind)) add({ ...saved, [key]: option }, types);
      for (const name of def.heard.types) add(saved, { ...types, [typeof own(ports.inputs, name) === "function" ? name + 0 : name]: ANY });
    } catch {}
    return { ...found as Ports, order };
  }

  function inOrder<T>(ports: Table<T>, known: Table<T>, order: readonly string[]): readonly (readonly [name: string, port: T, covered: boolean])[] {
    const names = Object.keys(ports);
    let at = 0;
    for (const key of order) {
      if (!Object.hasOwn(ports, key)) names.splice(at, 0, key);
      at = names.indexOf(key) + 1;
    }
    return names.map(name => [name, own(ports, name) ?? known[name], !Object.hasOwn(ports, name)]);
  }

  const rowOf = (name: string, i: number, count: number) => count > 1 ? `${name} ${i + 1}` : name;
  const MOST = 1000;

  function membersOf(key: string, row: Row, open: readonly string[], own: readonly string[], path: string) {
    const place = (name: string) => Number(name.slice(key.length)), stays = !row(0, 1).free || row(open.length, open.length + 1).value !== null, known = new Set([...open, ...own]);
    let min = 0;
    for (let turn = 0, count = -1; turn < 8 && known.size !== count; turn++) {
      count = known.size;
      for (min = 0; !row(min, Math.max(count, min + 1)).free;) if (++min > MOST) fail(path, "there must be an end to the inputs that can't stay free. Write optional(…) for the others");
      for (let i = 0; known.size < min; i++) known.add(key + i);
    }
    return { members: [...known].sort((a, b) => place(a) - place(b)), min, stays };
  }

  function settle(def: Def, ports: Ports, saved: Config, names: readonly string[], given: Table<Kind>, asks: (name: string, check: Check, value: unknown) => Verdict): Now {
    const { known } = def, slots = table<Slot>(), groups = table<Group>(), unused: string[] = [], stray: string[] = [], refused = table<Refused>();
    const config = table<unknown>(), values = table<unknown>(), locals = table<unknown>(), types = table<Kind>(), rows = table<readonly string[]>();
    function open(name: string, slot: Slot, covered: boolean, called = name) {
      slots[name] = slot;
      if (covered) unused.push(name);
      const wanted = own(saved, name);
      if (!slot.held) {
        if (!covered && wanted != null) refused[name] = { message: `${print(name, slot.label)} needs a wire. Remove the saved value for “${name}”.`, value: wanted };
        return;
      }
      config[name] = slot.value;
      if (wanted !== undefined && !sameValue(wanted, slot.value)) try {
        const value = suited(slot.kind, wanted, called), verdict = covered || !slot.check || slot.check.waits && sure || asks(name, slot.check, value);
        if (typeof verdict === "object") throw verdict;
        config[name] = value;
      } catch (error) {
        const { place } = troubleOf(error), line = place && typeof wanted === "string" && wanted.split("\n")[place[0] - 1]?.trim();
        if (!covered) refused[name] = { message: trace(error) + (line ? "\n" + line : ""), place, value: wanted };
      }
      if (!covered) values[name] = config[name];
    }
    for (const [name, kind] of Object.entries(given)) if (name.startsWith("channel:")) types[name] = kind;
    for (const [name, slot, covered] of inOrder(ports.settings, known.settings, known.order.settings)) if (!covered || !Object.hasOwn(ports.inputs, name)) open(name, slot, covered);
    const inputs = inOrder(ports.inputs, known.inputs, known.order.inputs), order: string[] = [];
    const add = (name: string, slot: Slot, covered: boolean, called?: string) => {
      if (covered && Object.hasOwn(slots, name)) return;
      if (Object.hasOwn(slots, name)) fail("inputs." + name, "a setting has this name");
      order.push(name);
      open(name, slot, covered, called);
      if (slot.held) locals[name] = config[name];
      if (!covered && Object.hasOwn(given, name)) types[name] = given[name];
    };
    for (const [row, [key, port, covered]] of inputs.entries()) {
      if (typeof port !== "function") {
        add(key, port, covered);
        continue;
      }
      const path = "inputs." + key, member = memberOf(key);
      if (!covered && Object.hasOwn(slots, key)) fail(path, "a setting has this name");
      if (!covered && Object.keys(ports.inputs).some(member)) fail(path, "numbered port name is reserved");
      const { members, min, stays } = membersOf(key, port, names.filter(member), Object.keys(saved).filter(member), path), count = members.length;
      const { kind, words, value, free } = port(count, count + 1), role: Role | undefined = value !== null ? "override" : free ? "optional" : undefined;
      groups[key] = { shape: taken(kind), words, members, row, ...role && { role }, ...stays && { stays, min } };
      members.forEach((name, i) => {
        const slot = port(i, count);
        add(name, { ...slot, label: slot.label ?? rowOf(sentence(key), i, count), held: slot.value !== null || Object.hasOwn(saved, name) }, covered, rowOf(key, i, count));
      });
      if (covered) unused.push(key);
      else rows[key] = members;
    }
    const learnt = (name: string) => [known.settings, known.inputs].some(ports => Object.hasOwn(ports, name.replace(/\d+$/, "0")));
    for (const name of [...names, ...Object.keys(saved)]) if (!order.includes(name)) {
      const used = Object.hasOwn(slots, name) || Object.hasOwn(groups, name), wired = names.includes(name);
      if (!wired && !used && learnt(name)) continue;
      if (!used) add(name, { kind: ANY, value: null, words: "", free: true, held: Object.hasOwn(saved, name) }, true);
      if (wired || !used) stray.push(name);
    }
    return {
      ports, slots, order, groups, unused, stray, refused, config: freezeTree(config), values: freezeTree(values), locals, wants: Object.fromEntries(order.map(key => [key, taken(slots[key].kind)])), facts: freezeTree({ types, def: { names: rows } }),
      judge(name, value) {
        const check = own(slots, name)?.check;
        return check ? asks(name, check, value) : null;
      },
    };
  }

  function register(kind: string, definition: Written, request: Registering) {
    if (definition === null || typeof definition !== "object") fail("default export", "expected an object");
    const { settings = {}, inputs = {}, outputs = {} } = definition;
    lastDefinition = { receiver: definition, settings, inputs, outputs };
    const {
      name: givenName,
      description = "",
      tags = [],
      icon = defaultIcon,
      accent = "#85bfff",
      execute = () => null,
      display = null,
    } = definition, name = givenName === undefined ? kind : givenName, { plays = false, saves = false, downloads = () => [], ahead, starts, instead = {}, whole }: Inner = Reflect.get(definition, inner) ?? {};
    if (typeof name !== "function" && (typeof name !== "string" || !name.trim())) fail("name", "expected a title, or a function of the settings that gives one");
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
    if (typeof saves !== "boolean") fail("saves", "expected a boolean");
    const downloaded = typeof downloads === "function" ? downloads() : null;
    if (!Array.isArray(downloaded) || !downloaded.every(part => typeof part?.file === "string" && Number.isFinite(part.size))) fail("downloads", "expected a function that gives the file and the size of each part that the node downloads");
    if (whole !== undefined && whole !== "each" && typeof whole !== "function") fail("whole", "expected a function");
    for (const [fact, port] of Object.entries({ ahead, starts })) if (port !== undefined && typeof port !== "string") fail(fact, "expected the name of an input");
    if (!Object.values(mapRecord(instead, "instead", names => names)).every(names => Array.isArray(names) && names.every(name => typeof name === "string"))) fail("instead", 'expected inputs for a setting, such as { file: ["value"] }');
    if (typeof execute !== "function") fail("execute", "expected a function");
    const generator = Object.prototype.toString.call(execute) === "[object AsyncGeneratorFunction]", background = generator || isAsync(execute);
    if (background && saves) fail("saves", "an async execute has no saver. Connect a Save node to an output instead");
    if (display !== null && typeof display !== "function") fail("display", "expected a function that gives the card");
    const open = typeof settings === "function" || typeof inputs === "function";
    function declaring<T>(given: Config | ((values: Config) => Config), form: Form): (values: Config) => T {
      const whole = (ports: Config) => portsOf(ports, form, slotOf) as T;
      if (typeof given === "function") return values => whole(call(definition, given, values, form));
      const ports = whole(given);
      return () => ports;
    }
    const declares: Def["declares"] = { settings: declaring(settings, "setting"), inputs: declaring(inputs, "input"), outputs: declaring(outputs, "output") };
    const heard: Read = { values: new Set(), types: new Set() }, asks = (unknown?: object) => within({ types: {}, def: { names: {} }, read: heard.types }, () => ask(declares, {}, heard, unknown));
    let first: Ports;
    try { first = asks(hole); } catch { first = asks(); }
    const def: Def = {
      declares, first, fixedSettings: typeof settings !== "function", known: { settings: {}, inputs: {}, order: { settings: [], inputs: [] } }, open, heard, verdicts: new Map(), ...typeof name === "function" ? { name } : { title: givenName === undefined ? /([^\\/]+)\.\w+$/.exec(request[3] ?? "")?.[1] : name.trim() },
      receiver: definition, execute, display, accent, plays, saves, ahead, whole,
      background, generator, request, assets: downloaded.map(({ file, size }) => ({ file, size: Math.round(size) })),
    }, { config, slots, ports, facts } = declared(def);
    def.first = ports;
    if (open) def.known = explored(def);
    within({ ...facts, read: heard.types }, () => { for (const [key, value] of Object.entries(config)) if (value !== null && !slots[key].check?.waits) slots[key].check?.asks(value); });
    for (const [key, port] of Object.entries(ports.inputs)) if (typeof outputs === "object" && typeof port === "function" && Object.hasOwn(outputs, key)) fail("inputs." + key, "a group can't share its name with an output");
    definitions.set(kind, def);
    return JSON.stringify({
      name: within({ ...facts, read: heard.types }, () => titled(def, config)) ?? (typeof name === "string" ? name.trim() : kind),
      name_is_default: givenName === undefined,
      saves,
      ahead,
      instead,
      starts,
      downloads: downloaded.length > 0,
      config,
      choices: choicesOf(Object.keys(config).map(key => [key, slots[key].kind])),
      description,
      tags: tags.map((tag) => tag.trim()),
      icon: icon.trim(),
      accent: parseInt(accent.slice(1), 16),
    });
  }

  function choicesOf(kinds: readonly (readonly [string, Kind])[]) {
    const choices: Record<string, Record<string, string>> = Object.create(null);
    for (const [key, { union = [] }] of kinds) for (const { literal } of union)
      if (typeof literal === "string") (choices[literal] ??= table())[key] = literal;
    return choices;
  }

  function recoverPorts() {
    const { settings = {}, inputs = {}, outputs = {}, receiver = {} } = lastDefinition ?? {};
    const config = table<unknown>(), types = table<Kind>();
    const lenient = (given: Config, form: Form, path: string) => {
      try { return slotOf(given, form, path); }
      catch { return slotOf({ [form]: ANY }, form, path); }
    };
    const read = (given: Config | ((values: Config) => Config), form: Form) => {
      const found: Record<string, unknown> = Object.create(null);
      try {
        for (const [key, port] of Object.entries(portsOf(typeof given === "function" ? call(receiver, given, { ...config }, form) : given, form, lenient))) {
          const slot = typeof port === "function" ? port(0, 1) : port, type = slot.written ?? ANY;
          found[key] = { [form]: slot.free ? core.optional(type) : type, value: slot.value, words: slot.words, label: slot.label };
          if (form === "input") types[key] = slot.kind;
          if (slot.held && slot.value !== null) config[key] = slot.value;
        }
      } catch {}
      return found;
    };
    return within({ types: {}, def: { names: {} } }, () => {
      const kept = { settings: read(settings, "setting"), inputs: read(inputs, "input") };
      for (const key of Object.keys(kept.inputs)) delete kept.settings[key];
      return JSON.stringify({ ...kept, outputs: within({ types, def: { names: {} } }, () => read(outputs, "output")) });
    });
  }

  const scalars = ["number", "boolean", "string"], options = {
    number: ["min", "max", "step", "unit", "span"], string: ["rows", "language", "hint", "help"], address: ["address", "save"], boolean: ["names"], vector: ["items", "length", "name", "names", "min", "max", "step", "unit"],
    array: ["items", "length"], points: ["items", "length"], struct: ["fields", "name"], transform: ["fields", "name"], path: ["fields", "name"], drawing: ["fields", "name"], mesh: ["mesh"], optional: ["optional"], union: ["union"], color: ["items", "length", "name", "min", "max"], choice: ["union"], literal: ["literal"], any: [], texture: [], sound: [],
  } satisfies Record<Shape["type"], readonly string[]>;

  function shape(value: unknown, path: string, free = false, ancestors: ReadonlySet<object> = new Set()): Kind {
    if (typeof value === "function") fail(path, "expected a type. Did you mean " + value.name + "()?");
    if (value === undefined) fail(path, "expected a type. An input without a cable has none");
    const parts = record(value as Shape, path), { type, items, length, fields, mesh, optional, union, literal } = parts;
    if (ancestors.has(parts)) fail(path, "recursive type");
    if (!Object.hasOwn(options, type)) fail(path, `unknown type "${type}"`);
    exactKeys(parts, ["type", ...options[type].filter(key => Object.hasOwn(parts, key))], path);
    const above = new Set(ancestors).add(parts), within = (value: unknown, name: string, free = false) => shape(value, path + name, free, above);
    const many = (types: Table<unknown>, free = false) => mapRecord(types, path, (type, path) => shape(type, path, free, above));
    const whole = (n: unknown) => typeof n === "number" && Number.isInteger(n) && n >= 0 && n <= 0xffffffff;
    if (length !== undefined && !whole(length)) fail(path, "expected a length");
    if (parts.name !== undefined && (typeof parts.name !== "string" || !parts.name.trim())) fail(path + ".name", "expected a name");
    for (const key of ["min", "max", "step"] as const) if (parts[key] !== undefined && !Number.isFinite(parts[key])) fail(path + "." + key, "expected a number");
    const made: Shape = { ...parts };
    if (type === "color") return { ...core.vector(4, { min: parts.min, max: parts.max }), name: "color" };
    if (type === "vector" && parts.name === "color" && parts.length !== 4) fail(path, "expected four numbers for a color");
    if (type === "vector" && items?.type !== "number") fail(path, "expected numbers in a vector");
    if (type === "array" || type === "points") Object.assign(made, { items: within(items, ".items") });
    if (type === "points" && !Object.values(made.items?.fields ?? {}).every(column)) fail(path, "expected columns of numbers, vectors, strings or booleans");
    if (options[type].some(key => key === "fields")) Object.assign(made, { type: "struct", ...type !== "struct" && { word: type }, fields: many(record(fields, path + ".fields"), true) });
    if (type === "mesh") {
      Object.assign(made, { mesh: many(record(mesh, path)) });
      if (made.mesh?.color && made.mesh.color.length !== 4) fail(path + ".color", "expected four numbers per vertex, red, green, blue and alpha");
      if (!Object.keys(made.mesh ?? {}).length) fail(path, "expected mesh attributes");
      for (const [key, { type, length }] of Object.entries(made.mesh ?? {})) if (type !== "number" && !(type === "vector" && length)) fail(path + "." + key, "expected a number or a fixed nonempty vector");
    }
    if (type === "optional") {
      if (!free) fail(path, "only an input, a setting or a field of a struct can be optional");
      Object.assign(made, { optional: within(optional, ".optional") });
    }
    if (type === "address") {
      const { address, save } = parts;
      if (typeof address !== "string") fail(path, "expected a file filter or an address beginning");
      if (save !== undefined && typeof save !== "boolean") fail(path + ".save", "expected a boolean");
      if (address.endsWith(":")) api.picker(address, save, path);
      Object.assign(made, { type: "string" });
    }
    if (options[type].some(key => key === "union")) {
      const members = (Array.isArray(union) ? union : fail(path + ".union", "expected a list of types")).map((item, i) => within(item, `.union[${i}]`));
      if (!members.length) fail(path, "expected at least one type");
      const kinds = members.flatMap(member => member.union ?? [member]);
      if (kinds.length === 1) return kinds[0];
      Object.assign(made, { type: "union", union: kinds });
    }
    if (type === "literal" && literal !== null && typeof literal !== "boolean" && typeof literal !== "string" && !Number.isFinite(literal)) fail(path, "expected a finite scalar or null literal");
    return made as Kind;
  }

  const column = ({ type, union, optional }: Kind): boolean => scalars.includes(type) || type === "vector" || !!(union ?? (optional && [optional]))?.every(column);

  const print = (key: string, label?: string) => label ?? (sentence(key) || key);

  function resources(slots: Table<Slot>, saved: Config, names: readonly string[]) {
    const files: FileSlot[] = [], wgsl: [string, string][] = [], channels: [string, boolean][] = [], speakers: string[] = [];
    function visit(key: string, kind: Kind, value: unknown, at = "") {
      const { address, save, items, fields, optional, union } = kind;
      if (address !== undefined) {
        if (!at && address === "channel:") channels.push([key, !!save]);
        if (address === "sound:" && save && typeof value === "string" && value) speakers.push(value);
        if (address.endsWith(":")) return;
        const endings = fileFilters(address).flatMap(([, list]) => list);
        const role = save ? "target" : address === "/" ? "folder" : address === "model/*" ? "model" : "file";
        files.push({ key, at, role, endings, fed: names.includes(key) });
      } else if (kind.language === "wgsl") wgsl.push([key, at]);
      else if (optional) visit(key, optional, value, at);
      else if (items && Array.isArray(value)) value.forEach((item, i) => visit(key, items, item, at + "/" + i));
      else if (fields && value && typeof value === "object") {
        for (const [name, field] of Object.entries(fields)) visit(key, field, own(value as Config, name), at + "/" + name.replaceAll("~", "~0").replaceAll("/", "~1"));
      } else if (union) {
        for (const part of union) {
          try { suited(part, value, key); } catch { continue; }
          visit(key, part, value, at);
          break;
        }
      }
    }
    for (const [key, slot] of Object.entries(slots)) visit(key, slot.kind, own(saved, key) ?? slot.value);
    return { channels: channels.length ? Object.fromEntries(channels) : undefined, speakers: speakers.length ? speakers : undefined, files: files.length ? files : undefined, wgsl: wgsl.length ? wgsl : undefined };
  }

  function resolveInputs(kind: string, saved: Config, names: readonly string[] = [], open: readonly string[] = [], given: Table<Kind> = {}) {
    const def = definitions.get(kind) ?? fail(kind, "unknown node kind"), { slots, order, groups, unused, stray, refused, config, values, locals, wants, facts } = declared(def, saved, [...names, ...open], given);
    const roles = table<Role>(), labels = table<string>(), words = table<string>();
    for (const key of order) {
      const role = unused.includes(key) ? "optional" : own(locals, key) != null ? "override" : slots[key].free ? "optional" : null;
      if (role) roles[key] = role;
      labels[key] = print(key, slots[key].label);
      if (slots[key].words) words[key] = slots[key].words;
    }
    for (const [key, group] of Object.entries(groups)) {
      labels[key] = print(key);
      if (group.words) words[key] = group.words;
      for (const name of group.members) if (words[name] === group.words) delete words[name];
    }
    for (const name of stray) {
      labels[name] ??= print(name, slots[name]?.label);
      roles[name] = "optional";
    }
    const title = within({ ...facts, read: def.heard.types }, () => titled(def, values));
    return { config, ...resources(slots, saved, names), inputs: { ...wants, ...Object.fromEntries(stray.filter(name => !Object.hasOwn(groups, name)).map(name => [name, taken(ANY)])) }, groups, locals, unused, stray, vacant: unused.filter(name => !names.includes(name)), refused, asked: [...def.heard.types], roles, labels: { title, inputs: labels }, words: { inputs: words }, outputs: {} };
  }

  function titled({ receiver, name }: Def, config: Config) {
    if (!name) return;
    const title = call(receiver, name, config);
    return title === undefined || typeof title === "string" && title.trim() ? title : fail("name", "expected a title for the node");
  }

  const misfits = (kind: string, saved: Config) => Object.keys(resolveInputs(kind, saved).refused);

  function feedbackShape(spec: Kind): Kind {
    if (!spec.union) return spec;
    const unique = new Map<string, Kind>(), variable = new Set(spec.union.filter(({ items, length }) => items && length === undefined).map(({ items }) => JSON.stringify(items)));
    for (const member of spec.union) {
      if (member.literal === null || member.items && member.length !== undefined && variable.has(JSON.stringify(member.items))) continue;
      unique.set(JSON.stringify(member), member);
    }
    const [first, ...others] = unique.values();
    return first ? others.length ? core.union(first, ...others) : first : literal(null);
  }

  function outputsOf({ declares }: Def, facts: Facts, config: Config, read: Set<string>, consulted?: (key?: PropertyKey) => void) {
    const groups = Object.keys(facts.def.names), values = new Proxy(config, {
      get(values, key) {
        consulted?.(key);
        if (typeof key === "string") {
          for (const name of groups) if (key.startsWith(name)) read.add(name);
        }
        return Object.hasOwn(values, key) ? Reflect.get(values, key) : undefined;
      },
      has(values, key) { consulted?.(key); return Object.hasOwn(values, key); },
      getOwnPropertyDescriptor(values, key) { consulted?.(key); return Reflect.getOwnPropertyDescriptor(values, key); },
      ownKeys(values) {
        consulted?.();
        for (const name of groups) read.add(name);
        return Reflect.ownKeys(values);
      },
    });
    return within({ ...facts, read }, () => declares.outputs(values));
  }

  function resolveOutputs(def: Def, config: Config, types: Table<Kind>, names: Table<readonly string[]>, feedback = false) {
    const read = new Set<string>(), slots = outputsOf(def, { types: freezeTree(types), def: { names } }, freezeTree(config), read);
    for (const key of Object.keys(slots)) if (Object.hasOwn(names, key)) fail("outputs." + key, "a group of inputs has this name");
    const written = table<Kind>();
    const outputs = mapRecord(slots, "outputs", ({ kind }) => feedback ? feedbackShape(bare(kind)) : bare(kind));
    for (const [name, slot] of Object.entries(slots)) if (slot.written && !sameValue(slot.written, outputs[name])) written[name] = slot.written;
    return {
      outputs, written,
      labels: Object.fromEntries(Object.entries(slots).map(([key, { label }]) => [key, print(key, label)])),
      words: Object.fromEntries(Object.entries(slots).filter(([, { words }]) => words).map(([key, { words }]) => [key, words])),
      asked: [...read],
      missing: Object.keys(slots).filter(key => slots[key].kind === ANY),
    };
  }

  const RUNS = 400, BRIEF = 100;
  function couldGive(kind: string, saved: Config, names: readonly string[], types: Table<Kind>, [ways, deciding]: readonly [Table<readonly Table<Kind>[]>, readonly string[] | null]) {
    const def = definitions.get(kind) ?? fail(kind, "unknown node kind");
    return watch.limit(() => {
      const found = table<Map<string, Kind>>(), known = new Map<string, Now>();
      let left = RUNS, missing = false;
      const absent = () => { missing = true; };
      const settings = new Set<string>();
      let allSettings = false;
      const consulted = (key?: PropertyKey) => {
        if (typeof key === "string") settings.add(key);
        else allSettings = true;
      };
      const usesValues = () => def.heard.types.size > 0 && (allSettings || [...settings].some(key => !def.fixedSettings || !Object.hasOwn(def.first.settings, key)));
      const explore = (more: Table<Kind>, open: readonly string[], first?: readonly string[] | null): boolean => {
        const read = new Set(first);
        if (!first) try {
          const given = { ...types, ...more }, all = [...new Set([...names, ...Object.keys(more)])];
          const trial: Record<string, Kind> = Object.create(null);
          for (const [name, kind] of Object.entries(more)) if (kind.fields && !Object.keys(kind.fields).length) {
            const fields = new Proxy(kind.fields, {
              get(_, key) { if (typeof key === "string" && key !== "toJSON") absent(); },
              has() { absent(); return false; },
              getOwnPropertyDescriptor() { absent(); return undefined; },
            });
            trial[name] = { ...named(kind), fields };
          }
          const run = () => {
            const heard = usesValues() ? [...def.heard.types] : [];
            const about = heard.length && Object.entries(given).filter(([name]) => heard.some(part => name.startsWith(part)));
            const key = JSON.stringify([all, about]), now = known.get(key) ?? declared(def, saved, all, given);
            known.set(key, now);
            try { return outputsOf(def, { ...now.facts, types: given, trial }, now.values, read, consulted); } catch { return {}; }
          };
          const before = usesValues();
          let made = run();
          if (!before && usesValues()) made = run();
          if (Object.keys(more).length) for (const [key, { kind }] of Object.entries(made)) {
            const plain = bare(kind);
            (found[key] ??= new Map()).set(JSON.stringify(plain), plain);
          }
        } catch {}
        if (missing) return false;
        const asked = open.filter(name => read.has(name));
        if (asked.reduce((runs, name) => runs * ways[name].length, 1) > left--) return false;
        return asked.every(name => {
          open = open.filter(other => other !== name);
          return ways[name].every(way => explore({ ...more, ...way }, open));
        });
      };
      const kinds = explore({}, Object.keys(ways), deciding) ? mapRecord(found, "outputs", kinds => [...kinds.values()]) : null;
      return { kinds, read: allSettings ? null : [...new Set([...settings, ...def.heard.values])] };
    }, BRIEF);
  }

  return { definitions, clearDefinition, register, recoverPorts, suited, declared, print, resolveInputs, misfits, resolveOutputs, couldGive, typeOf, plugged, kindOf, saidKind, within, shape, doubtful, judged, declaration: () => declaringValues };
};
