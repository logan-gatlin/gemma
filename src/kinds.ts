import { branches, native, ordinary, tuplePart, unfold } from "./native.ts";
import { any, union, fileFilters, fileKinds, type FileGroup } from "../libraries/core/internal.ts";
import type { Kind, Shape, Table } from "../libraries/core/index.ts";
import type { Declaration, NodeSignature, ValueType } from "./signatures.ts";
import type { Config, Def, Facts, Fail, FileSlot, Group, NodeInstance, Entry, Refused, Registering, Role, Shared, Slot, Step, Values } from "./types.ts";

interface NodeClass {
  new (): object;
  readonly meta?: { readonly name?: string; readonly description?: string; readonly tags?: readonly string[]; readonly icon?: string; readonly accent?: string };
}
interface Inner { readonly access?: "network" | "camera" | "microphone"; readonly files?: FileGroup | "Saved"; portWords?(config: Config): { inputs: Table<string>; outputs: Table<string> }; readonly rows?: Def["rows"]; readonly beside?: Table<string>; defaultValue?(name: string, node: object): unknown; readonly compileWGSL?: Def["compileWGSL"]; readonly plays?: Def["plays"]; readonly saves?: boolean; readonly ahead?: string; readonly instead?: Table<readonly string[]>; readonly starts?: string; downloads?(): Def["assets"] }

export default (api: Shared & Values & { onAir(name: string): Kind | undefined }) => {
  "use strict";
  const { lists, watch, atKey: own, mapRecord, snapshot, sameValue, sentenceOf, sentence, checkedValue, named, mediaIn, limited, memberOf, trace } = api, fail: Fail = api.fail;
  const { freezeTree, dictionary: table } = lists;
  const definitions = new Map<string, Def>(), inner = Symbol.for("gemma.inner");
  function suited(kind: Kind, value: unknown, key: string) {
    let fits;
    try {
      fits = freezeTree(limited(kind, checkedValue(kind, value, key)));
    } catch (error) {
      if (error instanceof TypeError) throw sentenceOf(sentence(key), kind, value);
      throw error;
    }
    if (mediaIn(fits)) fail(key, "an image, a mesh, a sound, or a long list only travels on cables");
    return fits;
  }

  const defaultIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/>
  </svg>`;

  function including(kind: Kind, member: Kind): Kind {
    if (kind.type === "any" || kind.type === member.type && kind.literal === member.literal) return kind;
    return { type: "union", union: [...kind.union ?? [kind], member] } as Shape as Kind;
  }

  function bare(kind: Kind & { nullable?: boolean; index?: Kind }): Kind {
    if (kind.nullable) {
      const { nullable, ...value } = kind;
      return including(bare(value), { type: "literal", literal: null } as Kind);
    }
    const { min, max, step, unit, span, names, rows, language, hint, help, address, save, ...rest } = kind, { items, optional, fields, mesh, union } = rest;
    if (address !== undefined) return { ...rest, type: "address" };
    return { ...rest, ...branches(kind, bare), ...items && { items: bare(items) }, ...optional && { optional: bare(optional) }, ...fields && { fields: mapRecord(fields, "fields", bare) }, ...mesh && { mesh: mapRecord(mesh, "mesh", bare) }, ...union && { union: union.map(bare) } };
  }

  const ANY = any();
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
    const { types, def: { names } }: Facts = asked ?? watch.node?.step ?? fail("typeOf", "only the functions of a node can ask for a type");
    if (Object.hasOwn(types, name)) {
      if (!asked && watch.node?.display && !watch.node.step.wired.has(name)) return;
      return types[name].type === "undefined" ? undefined : named(types[name]);
    }
    if (name.startsWith("channel:")) return api.onAir(name);
    if (Object.hasOwn(names, name)) return freezeTree(Object.fromEntries(names[name].map(key => [key, typeOf(key) as Kind | undefined])));
  }

  const plugged = (name: string) => !!(asked ?? watch.node?.step)?.wired.has(name);

  function kindOf(key: string): Kind | undefined {
    const step = watch.node?.step;
    return step && (own(step.slots, key)?.kind ?? own(step.outputs, key));
  }

  const vague = ({ type, optional, union }: Kind): boolean => type === "any" || !!(optional && vague(optional)) || !!union?.some(vague);
  function saidKind(step: Step, key: string, output: boolean): Kind | undefined {
    const { slots, shapes, outputs, def, types } = step;
    if (!output) return own(slots, key) && !vague(slots[key].kind) ? slots[key].kind : own(types, key) ?? own(shapes, key) ?? own(slots, key)?.kind;
    const group = def.outlets && Object.keys(def.outlets).find(name => memberOf(name)(key));
    const kind = own(def.signature.outputs, group ?? key)?.kind;
    if (kind && (kind.unit !== undefined || kind.names || kind.type === "address")) return compiled(kind, def.signature);
    return own(outputs, key);
  }

  function declared(def: Def, saved: Config, names: readonly string[]) {
    const local = def.create(saved);
    return { ...fixed(def, saved, names, {}, local.defaults), local };
  }

  const rowOf = (name: string, i: number, count: number) => count > 1 ? `${name} ${i + 1}` : name;
  const MOST = 1000;

  function hasPrivate(Node: NodeClass) {
    for (let parent = Node; parent && parent !== Function.prototype; parent = Object.getPrototypeOf(parent)) {
      if (/#[$_a-zA-Z]/.test(Function.prototype.toString.call(parent).replace(/["'`][^"'`\n]*["'`]/g, ""))) return true;
    }
    return false;
  }

  function restored(slot: Slot, value: unknown, key: string, refused?: Record<string, Refused>) {
    if (value === undefined) return slot.value;
    try {
      return suited(slot.kind, value, key);
    } catch (error) {
      if (refused) refused[key] = { message: trace(error) + " The default is used.", value };
      return slot.value;
    }
  }

  function compiled(kind: ValueType, signature: NodeSignature, resolving: readonly number[] = []): Kind {
    if (kind.type === "variable") {
      const bound = signature.variables[kind.id]?.bound;
      if (!bound || resolving.includes(kind.id)) return ANY;
      const value = compiled(bound, signature, [...resolving, kind.id]);
      return kind.nullable ? { ...value, nullable: true } as Kind : value;
    }
    const child = (part: ValueType) => compiled(part, signature, resolving);
    if (kind.type === "conditional") return { ...union(child(kind.yes), child(kind.no)), nullable: kind.nullable } as Kind;
    const fields = (parts: Table<ValueType>) => mapRecord(parts, "fields", child);
    if ("body" in kind) return { ...kind, body: child(kind.body) } as unknown as Kind;
    if ("parts" in kind) {
      const parts = kind.parts.map(child);
      if (kind.type === "tuple" && kind.variadic && kind.rest !== undefined)
        parts[kind.rest] = parts[kind.rest].items ?? ANY;
      return { ...kind, parts } as unknown as Kind;
    }
    if ("union" in kind) return { ...kind, type: "union", union: kind.union.map(child) } as Shape as Kind;
    if ("items" in kind) return { ...kind, items: child(kind.items), ...kind.type === "color" && { type: "vector", name: "color", length: 4 } } as Kind;
    if ("fields" in kind) return { ...kind, type: "struct", ...kind.type !== "struct" && { word: kind.type }, fields: fields(kind.fields), ...kind.index && { index: child(kind.index) } } as Kind;
    if ("mesh" in kind) return { ...kind, mesh: fields(kind.mesh) } as Kind;
    if ("optional" in kind) return { ...kind, optional: child(kind.optional) } as Kind;
    if (kind.type === "address") return { ...kind, type: "string" } as Kind;
    return kind as Kind;
  }

  function fixedSlot(signature: NodeSignature, decl: Declaration, value?: unknown): Slot {
    const { label, help: words = "", optional: free = false } = decl;
    const kind = compiled(decl.kind, signature);
    return { kind, value, words, label, free, held: true };
  }

  function initialOf(signature: NodeSignature, node: object) {
    const initial = table<unknown>();
    for (const key of Object.keys({ ...signature.args, ...signature.fields })) {
      const value = Object.getOwnPropertyDescriptor(node, key)?.value;
      if (value !== undefined) initial[key] = value;
    }
    return initial;
  }

  function fieldSlots(signature: NodeSignature, initial: Config) {
    return mapRecord({ ...signature.args, ...signature.fields }, "values", (decl, path) => {
      const key = path.slice(7), value = own(initial, key);
      const slot = fixedSlot(signature, decl);
      return { ...slot, value: value === undefined ? value : suited(slot.kind, snapshot(value, key, true), key), free: value === undefined };
    });
  }

  function fixedGroup(key: string, decl: Declaration, slot: Slot, names: readonly string[], row: number, initial?: number): Group {
    const { min } = decl.several!, known = new Set(names.filter(memberOf(key)));
    const index = (name: string) => Number(name.slice(key.length));
    let count = Math.max(min, known.size || initial || 0);
    if (initial === undefined) for (const name of known) count = Math.max(count, index(name) + 1);
    if (count > MOST) fail(key, "too many sockets");
    for (let i = 0; known.size < count; i++) known.add(key + i);
    const members = [...known].sort((a, b) => index(a) - index(b));
    return { row, min, stays: true, shape: bare(slot.kind), members, words: slot.words, role: min ? undefined : "optional" };
  }

  function fixed(def: Def, saved: Config, names: readonly string[], given: Table<Kind>, defaults = def.defaults) {
    const signature = def.signature, slots = table<Slot>(), inputs = table<Slot>(), refused = table<Refused>();
    const internal = Reflect.get(def.receiver, inner) as Inner | undefined;
    const config = table<unknown>(), locals = table<unknown>(), values = table<unknown>(), overrides = table<unknown>();
    for (const [name, slot] of Object.entries(defaults)) {
      slots[name] = slot;
      const argument = Object.hasOwn(signature.args, name);
      const value = own(saved, name);
      config[name] = slot.value;
      if (value === undefined) continue;
      (argument ? overrides : values)[name] = value;
      config[name] = restored(slot, value, name, refused);
    }
    const order: string[] = [], unused: string[] = [], types = table<Kind>(), wants = table<Kind>();
    const groups = table<Group>(), rows = table<readonly string[]>();
    const named = def.rows?.(config), parameters = named && table<Kind>();
    const beside = Object.entries(internal?.beside ?? {});
    const declaredInputs = Object.entries(signature.inputs);
    const parent = (key: string) => internal?.beside && own(internal.beside, key);
    if (beside.length) declaredInputs.sort(([a], [b]) => Number(!!parent(a)) - Number(!!parent(b)));
    for (const [key, decl] of declaredInputs) {
      const field = decl.field, local = field && own(config, field), base = fixedSlot(signature, decl, local);
      const entries = decl.several && named && own(named, key);
      if (entries) {
        rows[key] = entries.map(({ key }) => key);
        for (const { key: name, label, words = base.words, value, control } of entries) {
          if (!name || Object.hasOwn(slots, name) || Object.hasOwn(signature.inputs, name)) fail(key, "choose another name for " + name);
          const held = value !== undefined;
          const slot = { ...base, label, words, value, free: !held, held };
          order.push(name);
          inputs[name] = slot;
          wants[name] = bare(slot.kind);
          if (control) parameters![name] = bare(control);
          slots[name] = control ? { ...slot, port: slot.kind, kind: control } : slot;
          if (held) {
            if (Object.hasOwn(saved, name)) values[name] = saved[name];
            config[name] = locals[name] = restored(slots[name], own(saved, name), name, refused);
          }
          if (Object.hasOwn(given, name)) types[name] = given[name];
          else if (names.includes(name)) types[name] = slot.kind;
        }
        continue;
      }
      const master = parent(key), group = decl.several;
      let members: readonly string[] = [key];
      if (group) {
        if (master) {
          members = rows[master].map(name => key + name.slice(master.length));
          if (!members.length && Array.isArray(local) && local.length) members = [key + "0"];
        } else {
          const peers = beside.filter(([, owner]) => owner === key).map(([peer]) => peer);
          const all = [...names, ...Object.keys(saved)];
          const own = fixedGroup(key, decl, base, all, order.length, Array.isArray(local) ? local.length : 0);
          groups[key] = peers.length ? { ...own, beside: peers } : own;
          members = own.members;
        }
        rows[key] = members;
      }
      for (const [i, name] of members.entries()) {
        const held = group ? !!field || Object.hasOwn(saved, name) : !!field;
        const value = group && Array.isArray(local) ? internal?.defaultValue?.(name, config) ?? local[Math.min(local.length - 1, Number(name.slice(key.length)))] : undefined;
        const slot = group ? { ...base, value, label: rowOf(print(key, base.label), i, members.length), free: base.free || i >= group.min } : base;
        order.push(name);
        const control = field ? own(defaults, field) : undefined;
        const kind = group ? control?.kind.items : control?.kind;
        inputs[name] = { ...slot, held };
        wants[name] = bare(slot.kind);
        slots[name] = kind ? { ...slot, held, kind, port: slot.kind, free: slot.free && (!!group || !!control?.free) && !Object.hasOwn(saved, name) } : inputs[name];
        if (group && held) {
          if (Object.hasOwn(saved, name)) values[name] = saved[name];
          config[name] = locals[name] = restored(slots[name], own(saved, name), name, refused);
        } else if (field) locals[name] = local;
        if (Object.hasOwn(given, name)) types[name] = given[name];
        else if (names.includes(name)) types[name] = slot.kind;
      }
      if (group && field) config[field] = members.map(name => locals[name]);
    }
    for (const name of names) if (!Object.hasOwn(inputs, name) && !unused.includes(name)) {
      unused.push(name);
      order.push(name);
      inputs[name] = slots[name] = { kind: ANY, value: null, words: "", free: true, held: false };
      wants[name] = ANY;
    }
    return {
      slots, order, unused, stray: unused, refused, config: freezeTree(config), values: freezeTree(config), locals, wants, groups, parameters,
      facts: { types, def: { names: rows } }, local: { defaults, args: overrides, values },
    };
  }

  function factory(Node: NodeClass, args: Table<Kind>, saves: boolean, signature: NodeSignature) {
    const hidden = hasPrivate(Node);
    const generator = signature.execute === "generator";
    const background = generator || signature.execute === "async";
    if (background && saves) fail("saves", "an async execute has no saver. Connect a Save node to an output instead");
    return (saved: Config, previous?: NodeInstance, config?: Config): NodeInstance => {
      const values = table<unknown>(), overrides = table<unknown>(), accepted = table<unknown>(), rejected = table<Refused>();
      for (const [key, value] of Object.entries(saved)) {
        if (!Object.hasOwn(args, key)) {
          values[key] = value;
          continue;
        }
        overrides[key] = value;
        try { accepted[key] = suited(args[key], value, key); }
        catch (error) { rejected[key] = { value, message: trace(error) }; }
      }
      let local = previous;
      if (!local || !sameValue(local.args, overrides)) {
        const given = Object.keys(accepted).length ? JSON.parse(JSON.stringify(accepted)) : undefined;
        const made = given ? Reflect.construct(Node, Object.keys(args).map(key => own(given, key))) : new Node();
        const node = made as NodeInstance["node"];
        const initial = initialOf(signature, node);
        const { execute, display } = made as NodeInstance;
        if (execute !== undefined && typeof execute !== "function") fail("execute", "expected a function");
        if (display !== undefined && typeof display !== "function") fail("display", "expected a function");
        local = { mode: { generator, background }, rejected, hidden, memory: hidden, revision: 0, node, args: overrides, initial, defaults: fieldSlots(signature, initial), values: {}, execute: execute?.bind(node), display: display?.bind(node) };
      }
      for (const key of new Set([...Object.keys(local.values), ...Object.keys(values)])) {
        if (!Object.hasOwn(local.defaults, key) || sameValue(values[key], local.values[key])) continue;
        local.revision++;
        const value = !Object.hasOwn(values, key) ? local.initial[key]
          : config && Object.hasOwn(config, key) ? config[key] : restored(local.defaults[key], values[key], key);
        local.node[key] = value && typeof value === "object" ? snapshot(value, key) : value;
      }
      local.values = values;
      return local;
    };
  }

  function savable(config: Config) {
    return Object.fromEntries(Object.entries(config).filter(([, value]) => ordinary(value)));
  }

  function register(kind: string, Node: NodeClass, request: Registering) {
    if (typeof Node !== "function" || !Node.prototype || !/^class\b/.test(Function.prototype.toString.call(Node))) fail("default export", "expected a class. Use export default class");
    let signature = request[4] ?? fail(kind, "missing node signature");
    const { files }: Inner = Reflect.get(Node, inner) ?? {};
    if (files) {
      const endings = fileKinds.filter(k => files === "Saved" ? k.save : k.group === files).flatMap(k => k.names);
      const address = [...new Set(endings)].map(name => "." + name).join(",");
      const update = (decls: NodeSignature["fields"]) => {
        const { file } = decls;
        if (file?.kind.type !== "address") return decls;
        return { ...decls, file: { ...file, kind: { ...file.kind, address } } };
      };
      signature = { ...signature, fields: update(signature.fields), inputs: update(signature.inputs) };
    }
    const args = mapRecord(signature.args, "args", decl => compiled(decl.kind, signature));
    const meta = Node.meta ?? {};
    if (typeof meta !== "object") fail("meta", "expected an object");
    const { name, description = "", tags = [], icon = defaultIcon, accent = "#85bfff" } = meta;
    const { access, compileWGSL, rows, plays = false, saves = false, downloads = () => [], ahead, starts, instead = {} }: Inner = Reflect.get(Node, inner) ?? {};
    if (name !== undefined && (typeof name !== "string" || !name.trim())) fail("meta.name", "expected a nonempty string");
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
    for (const [fact, port] of Object.entries({ ahead, starts })) if (port !== undefined && typeof port !== "string") fail(fact, "expected the name of an input");
    if (!Object.values(mapRecord(instead, "instead", names => names)).every(names => Array.isArray(names) && names.every(name => typeof name === "string"))) fail("instead", 'expected inputs for an argument, such as { file: ["value"] }');
    const create = factory(Node, args, saves, signature);
    let defaults: Table<Slot> = {};
    if (Object.keys(signature.args).length || Object.keys(signature.fields).length) {
      let instance: object;
      try { instance = new Node(); }
      catch { instance = {}; }
      defaults = fieldSlots(signature, initialOf(signature, instance));
    }
    const def: Def = {
      title: name === undefined ? /([^\\/]+)\.\w+$/.exec(request[3] ?? "")?.[1] : name.trim(),
      receiver: Node, create, signature, defaults, args, compileWGSL, rows, accent, plays, saves, ahead,
      request, assets: downloaded.map(({ file, size }) => ({ file, size: Math.round(size) })),
    };
    const config = mapRecord(defaults, "fields", slot => slot.value);
    definitions.set(kind, def);
    return JSON.stringify({
      name: name?.trim() ?? kind,
      args: mapRecord(args, "args", bare),
      name_is_default: name === undefined,
      inherits_meta: !Object.hasOwn(Node, "meta") && "meta" in Node,
      compiles_wgsl: !!compileWGSL,
      saves,
      ahead,
      instead,
      starts,
      access,
      downloads: downloaded.length > 0,
      config: savable(config),
      choices: choicesOf(Object.keys(config).map(key => [key, defaults[key].kind])),
      description,
      tags: [...new Set([...tags.map(tag => tag.trim()), ...Object.values(defaults).flatMap(({ kind }) =>
        kind.address ? fileFilters(kind.address).flatMap(([, names]) => names) : [])])],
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

  const print = (key: string, label?: string) => label ?? (sentence(key) || key);

  function resources(slots: Table<Slot>, config: Config, names: readonly string[]) {
    const files: FileSlot[] = [], wgsl: [string, string][] = [], channels: [string, boolean][] = [], speakers: string[] = [];
    function visit(key: string, kind: Kind, value: unknown, at = "") {
      const form = native(kind);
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
      else if (form.type === "recursive" && value != null) visit(key, unfold(kind), value, at);
      else if (form.type === "tuple" && Array.isArray(value)) value.forEach((item, i) => visit(key, tuplePart(form, i, value.length), item, at + "/" + i));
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
    for (const [key, slot] of Object.entries(slots)) visit(key, slot.kind, own(config, key));
    return { channels: channels.length ? Object.fromEntries(channels) : undefined, speakers: speakers.length ? speakers : undefined, files: files.length ? files : undefined, wgsl: wgsl.length ? wgsl : undefined };
  }

  function resolveInputs(kind: string, saved: Config, names: readonly string[] = [], open: readonly string[] = [], args?: Config) {
    const def = definitions.get(kind) ?? fail(kind, "unknown node kind");
    if (args) {
      const values = table<unknown>();
      for (const [name, value] of Object.entries(saved)) if (!Object.hasOwn(def.args, name)) values[name] = value;
      for (const [name, value] of Object.entries(args)) if (Object.hasOwn(def.args, name)) values[name] = value;
      saved = values;
    }
    const { slots, order, groups, unused, stray, refused, config, locals, wants, local, parameters } = fixed(def, saved, [...names, ...open], {});
    const roles = table<Role>(), labels = table<string>(), words = table<string>();
    for (const key of order) {
      const role = unused.includes(key) ? "optional" : own(locals, key) !== undefined ? "override" : slots[key].free ? "optional" : null;
      if (role) roles[key] = role;
      labels[key] = print(key, slots[key].label);
      if (slots[key].words) words[key] = slots[key].words;
    }
    for (const [key, group] of Object.entries(groups)) {
      labels[key] = print(key, def.signature.inputs[key]?.label);
      if (group.words) words[key] = group.words;
      for (const name of group.members) if (words[name] === group.words) delete words[name];
    }
    for (const name of stray) {
      labels[name] ??= print(name, slots[name]?.label);
      roles[name] = "optional";
    }
    return { config: savable(config), parameters, args: local.args, values: local.values, ...resources(slots, config, names), inputs: { ...wants, ...Object.fromEntries(stray.filter(name => !Object.hasOwn(groups, name)).map(name => [name, ANY])) }, groups, locals: lists.view(locals, value => ordinary(value) ? value : null), unused, stray, vacant: unused.filter(name => !names.includes(name)), refused, roles, labels: { inputs: labels }, words: { inputs: words }, outputs: {} };
  }

  const misfits = (kind: string, saved: Config) => Object.keys(resolveInputs(kind, saved).refused);

  function resolveOutputs(def: Def, outlets: readonly string[] = []) {
    const outputGroups = table<Group>(), slots = table<Slot>();
    for (const [key, decl] of Object.entries(def.signature.outputs)) {
      const slot = fixedSlot(def.signature, decl);
      if (!decl.several) { slots[key] = slot; continue; }
      const group = outputGroups[key] = fixedGroup(key, decl, slot, outlets, Object.keys(slots).length);
      for (const [i, name] of group.members.entries()) slots[name] = { ...slot, label: rowOf(print(key, slot.label), i, group.members.length) };
    }
    const written = table<Kind>();
    const outputs = mapRecord(slots, "outputs", ({ kind }) => bare(kind));
    for (const [name, slot] of Object.entries(slots)) if (!sameValue(slot.kind, outputs[name])) written[name] = slot.kind;
    return {
      outputGroups: Object.keys(outputGroups).length ? outputGroups : undefined,
      outputs, written,
      labels: Object.fromEntries([
        ...Object.entries(slots).map(([key, { label }]) => [key, print(key, label)]),
        ...Object.keys(outputGroups).map(key => [key, print(key, def.signature.outputs[key].label)]),
      ]),
      words: Object.fromEntries(Object.entries({ ...slots, ...outputGroups }).filter(([, { words }]) => words).map(([key, { words }]) => [key, words])),
    };
  }

  function installed(entry: Entry, def: Def, previous?: NodeInstance) {
    const { args = {}, values = {} } = entry.interface, saved = { ...args, ...values };
    const names = Object.keys(entry.interface.inputs);
    try {
      const local = previous?.running && sameValue(previous.args, args) ? previous : def.create(saved, previous);
      const now = fixed(def, saved, names, entry.typed, local.defaults);
      if (def.signature.inputRow !== undefined) {
        const spec = entry.interface;
        for (const [key, kind] of Object.entries(spec.inputs)) {
          const value = own(spec.locals ?? {}, key);
          now.slots[key] = { kind, value, held: value !== undefined, free: spec.roles?.[key] === "optional", words: "" };
          now.facts.types[key] = entry.typed[key] ?? kind;
        }
        for (const [key, group] of Object.entries(spec.groups)) now.facts.def.names[key] = group.members;
        return { ...now, locals: spec.locals ?? {}, config: freezeTree({ ...now.config, ...spec.config }), local, error: undefined };
      }
      const align = () => {
        for (const key of Object.keys(now.facts.def.names)) {
          const field = def.signature.inputs[key].field;
          if (field && !sameValue(local.node[field], now.config[field])) {
            local.node[field] = snapshot(now.config[field], field);
            local.revision++;
          }
        }
      };
      if (local.running) local.install = () => { def.create(saved, local); align(); };
      else align();
      return { ...now, local, error: undefined };
    } catch (error) {
      return { ...fixed(def, saved, names, entry.typed), local: undefined, error: trace(error) };
    }
  }

  interface Placement {
    kind: string; args: Config; values: Config;
    names: string[]; open: string[]; outlets?: readonly string[];
  }

  function resolveGraph(nodes: readonly Placement[]) {
    return nodes.map(({ kind, args, values, names, open, outlets }) => {
      try {
        const spec = resolveInputs(kind, values, names, open, args);
        const def = definitions.get(kind)!;
        const out = resolveOutputs(def, outlets);
        const words = (Reflect.get(def.receiver, inner) as Inner | undefined)?.portWords?.(spec.config);
        if (words) {
          Object.assign(spec.words.inputs, words.inputs);
          Object.assign(out.words, words.outputs);
        }
        return { spec: { ...spec, outputGroups: out.outputGroups, outputs: out.outputs, written: out.written, labels: { ...spec.labels, outputs: out.labels }, words: { ...spec.words, outputs: out.words } } };
      } catch (reason) {
        return { error: trace(reason) };
      }
    });
  }

  return { resolveGraph, installed, definitions, register, suited, declared, print, resolveInputs, misfits, resolveOutputs, typeOf, plugged, kindOf, saidKind, within };
};
