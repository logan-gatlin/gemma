import { fileFilters } from "../libraries/core/internal.ts";
import type { Kind, Shape, Table } from "../libraries/core/index.ts";
import type { Check, Config, Def, Facts, Fail, FileSlot, Group, Known, Ports, Read, Refused, Registering, Role, Row, Shared, Slot, Step, Values, Verdict } from "./types.ts";

type Form = "setting" | "input" | "output";
interface Now {
  readonly ports: Ports; readonly slots: Table<Slot>; readonly order: readonly string[]; readonly groups: Table<Group>; readonly unused: readonly string[]; readonly stray: readonly string[]; readonly refused: Table<Refused>;
  readonly config: Config; readonly values: Config; readonly locals: Config; readonly wants: Table<Kind>; readonly facts: Facts; judge(name: string, value: unknown): Verdict | null;
}
type Written = Partial<Omit<Def, "name">> & {
  readonly name?: string | Def["name"]; readonly description?: string; readonly tags?: readonly string[]; readonly icon?: string; readonly channel?: string; readonly instead?: Table<readonly string[]>;
  readonly settings?: Config | ((values: Config) => Config); readonly inputs?: Config | ((values: Config) => Config); readonly outputs?: Config | ((values: Config) => Config);
  downloads?(): Def["assets"];
};

export default (api: Shared & Values) => {
  "use strict";
  const { core, lists, watch, record, exactKeys, mapRecord, snapshot, sameValue, sentenceOf, sentence, checkedValue, named, mediaIn, limited, memberOf, trace, troubleOf, sure = false } = api, fail: Fail = api.fail;
  const { freezeTree } = lists;
  const definitions = new Map<string, Def>();
  let lastDefinition: Written | null;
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

  const definitionKeys = [
    "name", "description", "tags", "icon", "accent", "settings", "inputs", "outputs",
    "display", "actions", "execute", "connect", "inFilm", "speaker", "drives", "saves", "downloads", "channel", "heavy", "restart", "ahead", "instead", "window", "camera", "types",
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

  function bare(kind: Kind): Kind {
    const { min, max, step, unit, span, names, rows, language, hint, help, address, save, ...rest } = kind, { items, optional, fields, mesh, union } = rest;
    if (address !== undefined) return { ...rest, type: "address" };
    return { ...rest, ...items && { items: bare(items) }, ...optional && { optional: bare(optional) }, ...fields && { fields: mapRecord(fields, "fields", bare) }, ...mesh && { mesh: mapRecord(mesh, "mesh", bare) }, ...union && { union: union.map(bare) } };
  }

  const ANY = core.any(), ONE = { type: "one" as string } as Kind;
  const taken = (kind: Kind): Kind => ![kind, ...kind.union ?? []].some(({ type }) => type === "any") ? bare(kind) : kind.union?.some(({ type }) => type === "array" || type === "points") ? ANY : ONE;

  function slotOf(given: unknown, form: Form, path: string): Slot {
    const { [form]: raw, value = null, words = "", label, check, ...rest } = (typeof given === "object" && given && Object.hasOwn(given, form) ? given : { [form]: given }) as Table<unknown>, [unknown] = Object.keys(rest);
    if (unknown !== undefined) fail(path, "unexpected " + unknown);
    if (typeof words !== "string") fail(path, "expected words that say what it does");
    if (label !== undefined && (typeof label !== "string" || !label.trim())) fail(path, "expected a label to print");
    const type = raw === undefined ? ANY : shape(raw, path, form !== "output"), free = type.type === "optional", inner = type.optional ?? type;
    const first = value === null ? null : suited(inner, snapshot(value, path), path);
    return { kind: inner, value: first, words: words.trim(), label: label as string | undefined, free, held: form !== "output" && (form === "setting" || free || first !== null), check: checkOf(check, path + ".check") };
  }

  const made = new Set<unknown>(Object.values(core));
  function portsOf(declared: unknown, form: "input" | "output" | "setting", read = slotOf): Record<string, Slot | Row> {
    const side = form + "s";
    return Object.fromEntries(Object.entries(record(declared, side)).filter(([, given]) => form === "output" ? given !== false : given !== undefined && given !== null && given !== false).map(([key, given]) => {
      const path = side + "." + key;
      if (form !== "setting" && key.startsWith(">")) fail(path, "the name of a port can't begin with >");
      if (key === "error") fail(path, "a port or setting can't be called error. That is where a node says what is wrong");
      if (Array.isArray(given)) fail(path, `expected a type or ${form}(…)`);
      if (typeof given !== "function") return [key, read(given, form, path)];
      if (made.has(given)) fail(path, "expected a type. Did you mean " + given.name + "()?");
      if (form !== "input") fail(path, "only a group of inputs grows");
      if (!key.trim()) fail(path, "expected a name for the group");
      return [key, (i, count) => read(given(i, count), form, path)];
    }));
  }

  const barred: Table<string> = {
    speaker: "an async execute can't play a sound. Connect a Speaker node to an output instead",
    drives: "an async execute can't move a control. Connect a node without async to an output, and let that one do it",
    saves: "an async execute has no saver. Connect a Save node to an output instead",
  };

  let asked: Facts | null = null;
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
      return types[name].literal === null ? undefined : named(types[name]);
    }
    if (Object.hasOwn(names, name)) return freezeTree(Object.fromEntries(names[name].map(key => [key, typeOf(key) as Kind | undefined])));
  }

  function kindOf(key: string): Kind | undefined {
    const step = watch.node?.step;
    return step && (step.slots[key]?.kind ?? step.outputs[key]);
  }

  const vague = ({ type, optional, union }: Kind): boolean => type === "any" || !!(optional && vague(optional)) || !!union?.some(vague);
  function saidKind(step: Step, key: string, output: boolean): Kind | undefined {
    const { slots, shapes, outputs, def, types, config } = step;
    if (!output) return slots[key] && !vague(slots[key].kind) ? slots[key].kind : shapes[key] ?? slots[key]?.kind;
    const said = step.looks ??= mapRecord(within({ types, def }, () => def.declares.outputs(freezeTree(config))), "outputs", ({ kind }: Slot) => kind);
    return said[key] && !vague(said[key]) ? said[key] : outputs[key];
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
    let ports = def.first, values: Config = {}, facts: Facts = { types: given, def: { names: {} } };
    const { heard } = def;
    for (let turn = 0; ; turn++) {
      const now = within({ ...facts, read: heard.types }, () => {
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
    if (waits && sure) return true;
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
    const found: Record<keyof Ports, Record<string, Slot | Row>> = { settings: {}, inputs: {} }, order: Record<keyof Ports, string[]> = { settings: [], inputs: [] };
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

  const own = <T>(from: Table<T>, key: string): T | undefined => Object.hasOwn(from, key) ? from[key] : undefined;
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
    const { known } = def, slots: Record<string, Slot> = {}, groups: Record<string, Group> = {}, unused: string[] = [], stray: string[] = [], refused: Record<string, Refused> = {};
    const config: Record<string, unknown> = {}, values: Record<string, unknown> = {}, locals: Record<string, unknown> = {}, types: Record<string, Kind> = {}, rows: Record<string, readonly string[]> = {};
    function open(name: string, slot: Slot, covered: boolean, called = name) {
      slots[name] = slot;
      if (covered) unused.push(name);
      if (!slot.held) return;
      config[name] = slot.value;
      const wanted = own(saved, name);
      if (wanted !== undefined && !sameValue(wanted, slot.value)) try {
        const value = suited(slot.kind, wanted, called), verdict = covered || !slot.check || asks(name, slot.check, value);
        if (typeof verdict === "object") throw verdict;
        config[name] = value;
      } catch (error) {
        const { place } = troubleOf(error), line = place && typeof wanted === "string" && wanted.split("\n")[place[0] - 1]?.trim();
        if (!covered) refused[name] = { message: trace(error) + (line ? "\n" + line : ""), place, value: wanted };
      }
      if (!covered) values[name] = config[name];
    }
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
    for (const name of [...names, ...Object.keys(saved)]) if (!order.includes(name)) {
      const used = Object.hasOwn(slots, name) || Object.hasOwn(groups, name);
      if (!used) add(name, { kind: ANY, value: null, words: "", free: true, held: Object.hasOwn(saved, name) }, true);
      if (!used || names.includes(name)) stray.push(name);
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
    lastDefinition = definition;
    record(definition, "default export");
    for (const key of Object.keys(definition)) checkKey(key);
    const {
      name = kind,
      description = "",
      tags = [],
      icon = defaultIcon,
      accent = "#85bfff",
      settings = {},
      inputs = {},
      outputs = {},
      execute = () => null,
      connect,
      inFilm,
      display = null,
      speaker = false,
      drives = false,
      saves = false,
      downloads = () => [],
      window,
      camera,
      channel,
      heavy,
      restart = [],
      ahead,
      instead = {},
    } = definition;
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
    for (const [flag, value] of Object.entries({ speaker, drives, saves })) if (typeof value !== "boolean") fail(flag, "expected a boolean");
    const downloaded = typeof downloads === "function" ? downloads() : null;
    if (!Array.isArray(downloaded) || !downloaded.every(part => typeof part?.file === "string" && Number.isFinite(part.size))) fail("downloads", "expected a function that gives the file and the size of each part that the node downloads");
    if (window !== undefined && (typeof window?.monitor !== "string" || !["undefined", "function"].includes(typeof window.fit))) fail("window", "expected the name of the setting with the monitor, and fit may be a function that fits the picture");
    if (camera !== undefined && (typeof camera?.name !== "string" || typeof camera.on !== "string" || !["undefined", "function"].includes(typeof camera.fit))) fail("camera", "expected the ports with the name and the switch, and fit may be a function that fits the picture");
    if (ahead !== undefined && typeof ahead !== "string") fail("ahead", "expected the name of an input");
    if (!Object.values(mapRecord(instead, "instead", names => names)).every(names => Array.isArray(names) && names.every(name => typeof name === "string"))) fail("instead", 'expected inputs for a setting, such as { file: ["value"] }');
    if (Object.hasOwn(definition, "execute") && typeof definition.execute !== "function")
      fail("execute", "expected a function");
    if (connect !== undefined && typeof connect !== "function") fail("connect", "expected a function");
    if (inFilm !== undefined && (typeof inFilm !== "function" && inFilm !== true || !connect || !Object.hasOwn(definition, "execute")))
      fail("inFilm", "expected true or a function, on a node with connect and execute");
    const background = isAsync(execute);
    if (background) for (const flag in barred) if ((definition as Table<unknown>)[flag]) fail(flag, barred[flag]);
    if (connect !== undefined && background) fail("connect", "a node with a live connection can't run in the background");
    if (!Array.isArray(restart) || !restart.every(port => typeof port === "string")) fail("restart", "expected a list of inputs");
    if (restart.length && !background) fail("restart", "only an async execute can be stopped");
    if (heavy !== undefined) {
      if (!(heavy > 0)) fail("heavy", "expected a number of bytes");
      if (background || connect !== undefined || speaker || drives || saves) fail("heavy", "only a plain node can leave the tick when its inputs are heavy");
    }
    if (display !== null && typeof display !== "function") fail("display", "expected a function that gives the card");
    const taken = waves.find(wave => typeof settings === "object" && Object.hasOwn(settings, wave));
    if (taken) fail(taken, `only a node with channel: "${taken}" has this setting, and it gets it by itself`);
    if (channel !== undefined && !waves.includes(channel)) fail("channel", "expected \"transmits\" or \"receives\"");
    const wave = Object.fromEntries((channel === "transmits" ? [channel, "description", "icon", "category"] : channel ? [channel] : []).map(key => [key, core.setting(core.string())]));
    const actions = mapRecord(definition.actions ?? {}, "actions", (handler, path) => {
      if (typeof handler !== "function") fail(path, "expected an action handler");
      return handler;
    });
    const open = typeof settings === "function" || typeof inputs === "function";
    function declaring<T>(given: Config | ((values: Config) => Config), form: Form): (values: Config) => T {
      const whole = (ports: Config) => portsOf(form === "setting" ? { ...wave, ...ports } : ports, form) as T;
      if (typeof given === "function") return values => whole(given(values));
      const ports = whole(given);
      return () => ports;
    }
    const declares: Def["declares"] = { settings: declaring(settings, "setting"), inputs: declaring(inputs, "input"), outputs: declaring(outputs, "output") };
    const heard: Read = { values: new Set(), types: new Set() }, asks = (unknown?: object) => within({ types: {}, def: { names: {} }, read: heard.types }, () => ask(declares, {}, heard, unknown));
    let first: Ports;
    try { first = asks(hole); } catch { first = asks(); }
    const def: Def = {
      declares, first, known: { settings: {}, inputs: {}, order: { settings: [], inputs: [] } }, open, heard, verdicts: new Map(), ...typeof name === "function" ? { name } : { title: definition.name === undefined ? /([^\\/]+)\.\w+$/.exec(request[3] ?? "")?.[1] : name.trim() },
      execute, connect, inFilm, answers: connect !== undefined && Object.hasOwn(definition, "execute"), display, actions, accent, speaker, drives, saves, window, camera, ahead,
      background, heavy, restart, request, assets: downloaded.map(({ file, size }) => ({ file, size: Math.round(size) })),
    }, { config, slots, ports, facts } = declared(def);
    def.first = ports;
    if (open) def.known = explored(def);
    within({ ...facts, read: heard.types }, () => { for (const [key, value] of Object.entries(config)) if (value !== null && !slots[key].check?.waits) slots[key].check?.asks(value); });
    for (const [key, port] of Object.entries(ports.inputs)) if (typeof outputs === "object" && typeof port === "function" && Object.hasOwn(outputs, key)) fail("inputs." + key, "a group can't share its name with an output");
    definitions.set(kind, def);
    return JSON.stringify({
      name: within({ ...facts, read: heard.types }, () => titled(def, config)) ?? (typeof name === "string" ? name.trim() : kind),
      name_is_default: definition.name === undefined,
      connected: connect !== undefined,
      speaker,
      drives,
      saves,
      ahead,
      instead,
      camera: camera !== undefined,
      downloads: downloaded.length > 0,
      config,
      choices: choicesOf(Object.keys(config).map(key => [key, slots[key].kind])),
      window: window?.monitor,
      description,
      tags: tags.map((tag) => tag.trim()),
      icon: icon.trim(),
      accent: parseInt(accent.slice(1), 16),
    });
  }

  function choicesOf(kinds: readonly (readonly [string, Kind])[]) {
    const choices: Record<string, Record<string, string>> = Object.create(null);
    for (const [key, { union = [] }] of kinds) for (const { literal } of union)
      if (typeof literal === "string") (choices[literal] ??= {})[key] = literal;
    return choices;
  }

  function recoverPorts() {
    const { settings = {}, inputs = {}, outputs = {} } = lastDefinition ?? {}, found: Record<Form, Record<string, Slot>> = { setting: {}, input: {}, output: {} };
    const lenient = (value: unknown, form: Form, path: string): Slot => {
      try { return slotOf(value, form, path); } catch { return { kind: ANY, value: null, words: "", free: false, held: false }; }
    };
    const config: Record<string, unknown> = {}, values = () => ({ ...config });
    const read = (given: Config | ((values: Config) => Config), form: Form) => {
      try {
        for (const [key, port] of Object.entries(portsOf(typeof given === "function" ? given(values()) : given, form, lenient))) {
          const slot = typeof port === "function" ? port(0, 1) : port;
          found[form][key] = slot;
          if (slot.held && slot.value !== null) config[key] = slot.value;
        }
      } catch {}
    };
    within({ types: {}, def: { names: {} } }, () => {
      read(settings, "setting");
      read(inputs, "input");
      within({ types: mapRecord(found.input, "inputs", ({ kind }) => kind), def: { names: {} } }, () => read(outputs, "output"));
    });
    const kinds = (ports: Table<Slot>, form = bare) => mapRecord(ports, "ports", ({ kind }) => form(kind));
    return JSON.stringify({ config, inputs: kinds(found.input, taken), outputs: kinds(found.output) });
  }

  const scalars = ["number", "boolean", "string"], options = {
    number: ["min", "max", "step", "unit", "span"], string: ["rows", "language", "hint", "help"], address: ["address", "save"], boolean: ["names"], vector: ["items", "length", "name", "names", "min", "max", "step", "unit"],
    array: ["items", "length"], points: ["items", "length"], struct: ["fields", "name"], transform: ["fields", "name"], path: ["fields", "name"], drawing: ["fields", "name"], mesh: ["mesh"], optional: ["optional"], union: ["union"], color: ["union"], choice: ["union"], literal: ["literal"], any: [], texture: [], sound: [],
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
    if (type === "vector" && items?.type !== "number") fail(path, "expected numbers in a vector");
    if (type === "array" || type === "points") Object.assign(made, { items: within(items, ".items") });
    if (type === "points" && !Object.values(made.items?.fields ?? {}).every(column)) fail(path, "expected columns of numbers, vectors, strings or booleans");
    if (options[type].some(key => key === "fields")) Object.assign(made, { type: "struct", ...type !== "struct" && { word: type }, fields: many(record(fields, path + ".fields"), true) });
    if (type === "mesh") {
      Object.assign(made, { mesh: many(record(mesh, path)) });
      if (!Object.keys(made.mesh ?? {}).length) fail(path, "expected mesh attributes");
      for (const [key, { type, length }] of Object.entries(made.mesh ?? {})) if (type !== "number" && !(type === "vector" && length)) fail(path + "." + key, "expected a number or a fixed nonempty vector");
    }
    if (type === "optional") {
      if (!free) fail(path, "only an input, a setting or a field of a struct can be optional");
      Object.assign(made, { optional: within(optional, ".optional") });
    }
    if (type === "address") Object.assign(made, { type: "string", address: parts.address ?? "" });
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

  function filesOf(slots: Table<Slot>, saved: Config, names: readonly string[]) {
    const files: FileSlot[] = [];
    function visit(key: string, kind: Kind, value: unknown, at = "") {
      const { address, save, items, fields, optional, union } = kind;
      if (address !== undefined) {
        if (address.endsWith(":")) return;
        const endings = fileFilters(address).flatMap(([, list]) => list);
        const role = save ? "target" : address === "/" ? "folder" : address === "model/*" ? "model" : "file";
        files.push({ key, at, role, endings, fed: names.includes(key) });
      } else if (optional) visit(key, optional, value, at);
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
    return files.length ? files : undefined;
  }

  function resolveInputs(kind: string, saved: Config, names: readonly string[] = [], open: readonly string[] = [], given: Table<Kind> = {}) {
    const def = definitions.get(kind) ?? fail(kind, "unknown node kind"), { slots, order, groups, unused, stray, refused, config, values, locals, wants, facts } = declared(def, saved, [...names, ...open], given);
    const roles: Record<string, Role> = {}, labels: Record<string, string> = {}, words: Record<string, string> = {};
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
    return { config, files: filesOf(slots, saved, names), inputs: { ...wants, ...Object.fromEntries(stray.filter(name => !Object.hasOwn(groups, name)).map(name => [name, taken(ANY)])) }, groups, locals, unused, stray, vacant: unused.filter(name => !names.includes(name)), refused, asked: [...def.heard.types], roles, labels: { title, inputs: labels }, words: { inputs: words }, outputs: {} };
  }

  function titled({ name }: Pick<Def, "name">, config: Config) {
    if (!name) return;
    const title = name(config);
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
    return first ? others.length ? core.union(first, ...others) : first : core.literal(null);
  }

  function resolveOutputs({ declares }: Def, config: Config, types: Table<Kind>, names: Table<readonly string[]>, feedback = false) {
    const slots = within({ types: freezeTree(types), def: { names } }, () => declares.outputs(freezeTree(config)));
    for (const key of Object.keys(slots)) if (Object.hasOwn(names, key)) fail("outputs." + key, "a group of inputs has this name");
    return {
      outputs: mapRecord(slots, "outputs", ({ kind }) => feedback ? feedbackShape(bare(kind)) : bare(kind)),
      labels: Object.fromEntries(Object.entries(slots).map(([key, { label }]) => [key, print(key, label)])),
      words: Object.fromEntries(Object.entries(slots).filter(([, { words }]) => words).map(([key, { words }]) => [key, words])),
    };
  }

  return { definitions, barred, clearDefinition, register, recoverPorts, suited, declared, print, resolveInputs, misfits, resolveOutputs, typeOf, kindOf, saidKind, within, shape, doubtful, judged };
};
