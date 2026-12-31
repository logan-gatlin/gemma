import { ElementFlags, SymbolFlags, TypeFlags as F, type Checker, type Signature, type Symbol, type Type } from "typescript/async";
import type { Node } from "typescript/ast";
import type { Declaration, NodeSignature, ValueType } from "../src/signatures.ts";
import { declared, decorate, fail, from, literal, markers, writtenOrder, type Site } from "./details.ts";

const numeric: ValueType = { type: "number" };
const color: ValueType = { type: "color", name: "color", length: 4, items: numeric, min: 0, max: 1 };
const names = {
  "graphics/drawing": { Drawing: "drawing", Gradient: "gradient" },
  "graphics/knots": { Path: "path" },
  "graphics/pieces": { Piece: "text piece" },
  "motion/elements": { Place: "place" },
  "scene/shapes": { Light: "light", Shader: "surface shader", Material: "material", Thing: "object", Scene: "scene", Force: "force", Lines: "lines" },
  "scene/view": { Camera: "camera", Lens: "lens" },
  "scene/places": { Place: "place" },
  "scene/rig": { Rig: "rig" },
  "scene/attachment": { DrawingPiece: "drawing piece" },
};
const canonical = new WeakMap<Checker, Map<string, Promise<Map<number | string, string>>>>();
async function mappedKey(checker: Checker, fields: readonly Symbol[]) {
  const types = await checker.getTypeOfSymbol([...fields]);
  return JSON.stringify(await Promise.all(fields.map(async (field, i) => [
    field.name, field.flags & SymbolFlags.Optional, field.declarations[0]?.path, (await declared(field))?.getStart(), types[i].id,
  ])));
}
async function nameOf(checker: Checker, type: Type, fields: readonly Symbol[]) {
  const source = fields.find(field => Object.keys(names).some(name => from(field, name)));
  const path = source?.declarations[0]?.path;
  if (!path) return;
  let files = canonical.get(checker);
  if (!files) canonical.set(checker, files = new Map());
  if (!files.has(path)) files.set(path, (async () => {
    const found = new Map<number | string, string>(), module = await checker.getSymbolOfSourceFile(path);
    const table = Object.entries(names).find(([file]) => from(source, file))?.[1];
    if (module && table) for (const key of await checker.getExportsOfModule(module)) {
      if (Object.hasOwn(table, key.name)) {
        const named = await checker.getDeclaredTypeOfSymbol(key), name = Reflect.get(table, key.name);
        found.set(named.id, name);
        if (named.isMappedType()) found.set(await mappedKey(checker, await named.getProperties()), name);
      }
      if (key.name === "Layer" && from(key, "graphics/drawing")) {
        const stroke = await (await checker.getDeclaredTypeOfSymbol(key)).getProperty("stroke");
        if (stroke) found.set((await (await checker.getTypeOfSymbol(stroke)).getNonNullableType()).id, "stroke");
      }
      if (key.name === "Lines" && from(key, "scene/shapes")) {
        const links = await (await checker.getDeclaredTypeOfSymbol(key)).getProperty("links");
        const [item] = links ? await (await checker.getTypeOfSymbol(links)).getAliasTypeArguments() : [];
        if (item) found.set(item.id, "link");
      }
    }
    return found;
  })());
  const found = await files.get(path)!;
  return found.get(type.id) ?? (type.isMappedType() ? found.get(await mappedKey(checker, fields)) : undefined);
}

const members = async (type: Type): Promise<readonly Type[]> => type.isUnionType() ? type.getTypes() : [type];

export async function element(checker: Checker, type: Type, site: Site) {
  if (!type.isTypeReference() || !await checker.isArrayType(type)) fail(site, "must be a list.");
  return (await checker.getTypeArguments(type))[0];
}

export function builtin(symbol?: Symbol) {
  if (symbol?.declarations.some(d => /[\\/]lib\.es[\w.]*\.d\.ts$/.test(d.path))) return symbol.name;
}
const typed = /^(?:(?:Uint|Int)(?:8|16|32)|Uint8Clamped|Float(?:16|32|64)|Big(?:Uint|Int)64)Array$/;
export const native = (name: string) => typed.test(name) || /^(?:Date|(?:Readonly)?(?:Map|Set))$/.test(name);

export class Types {
  checker: Checker;
  variables: NodeSignature["variables"] = [];
  bounds: (Type | undefined)[] = [];
  sockets = new Map<number, Declaration>();
  ids = new Map<number, number>();
  parameters = new Map<Node, number>();
  cache = new Map<number, ValueType>();
  visiting = new Map<number, { id: number; recursive: boolean; open: boolean }>();

  constructor(checker: Checker) {
    this.checker = checker;
  }

  async bind(call: Signature, at: Site) {
    const params = await call.getTypeParameters(), sites = new Map<number, Site>();
    for (const param of params) {
      const symbol = await param.getSymbol();
      if (!symbol?.name) fail(at, "has a type parameter without a name.");
      const id = this.variables.push({ name: symbol.name }) - 1;
      this.ids.set(param.id, id);
      const declaration = await declared(symbol);
      if (declaration) this.parameters.set(declaration, id);
      sites.set(id, { at: declaration ?? at.at, path: symbol.name });
    }
    for (const param of params) {
      const id = this.ids.get(param.id)!, entry = this.variables[id], site = sites.get(id)!;
      const bound = await this.checker.getConstraintOfTypeParameter(param);
      this.bounds.push(bound);
      const fallback = await this.checker.getDefaultFromTypeParameter(param);
      if (fallback) entry.fallback = await this.constraint(fallback, site);
      if (!bound || bound.flags & F.Unknown) continue;
      const port = bound.isIntersectionType() ? await this.port([bound], site, false) : undefined;
      if (port?.several) {
        this.sockets.set(id, { ...port, several: { ...port.several, id } });
        entry.bound = { type: "array", items: port.kind };
      } else entry.bound = await this.constraint(bound, site);
    }
  }

  async parameter(t: Type) {
    while (t.isSubstitutionType()) t = await t.getBaseType();
    const id = this.ids.get(t.id);
    if (id !== undefined || !t.isTypeParameter()) return id;
    const symbol = await t.getSymbol();
    const declaration = symbol && await declared(symbol);
    return declaration && this.parameters.get(declaration);
  }

  async port(types: Type[], site: Site, optional: boolean, input = false): Promise<Declaration> {
    const membersOfPort = (await Promise.all(types.map(members))).flat();
    const variants = membersOfPort.filter(t => !(t.flags & F.Undefined));
    let omitted = optional || variants.length !== membersOfPort.length;
    const presence = () => !omitted ? {} : input && !optional ? { absent: true } : { optional: true };
    if (input && variants.length === 1 && variants[0].isTypeParameter()) {
      const id = await this.parameter(variants[0]), port = id === undefined ? undefined : this.sockets.get(id);
      if (port) return { ...port, ...presence() };
    }
    if (variants.length === 1 && variants[0].isIntersectionType()) {
      const { parts, controls: { several, ...rest } } = await markers(this.checker, variants[0], site);
      if (several !== undefined) {
        if (!Number.isSafeInteger(several) || several < 0 || several > 0xffffffff || parts.length !== 1 || Object.keys(rest).length)
          fail(site, "needs a nonnegative whole minimum and one type for its sockets.");
        const item = await element(this.checker, parts[0], site);
        omitted ||= (await members(item)).some(t => t.flags & F.Undefined);
        return { kind: await this.kind([item], site, omitted), several: { min: several }, ...presence() };
      }
    }
    return { kind: await this.kind(types, site, omitted), ...presence() };
  }

  private async read(t: Type, site: Site): Promise<ValueType> {
    const cached = this.cache.get(t.id);
    if (cached) return cached;
    const above = this.visiting.get(t.id);
    if (above) {
      above.recursive = true;
      for (const frame of this.visiting.values()) if (frame.id > above.id) frame.open = true;
      return { type: "reference", id: above.id };
    }
    if (this.visiting.size >= 64) fail(site, "is nested too deeply. Check whether each step of a recursive type changes its arguments.");
    const frame = { id: this.visiting.size, recursive: false, open: false };
    this.visiting.set(t.id, frame);
    try {
      const body = t.isUnionType() ? await this.kind(await t.getTypes(), site) : await this.single(t, site);
      const value: ValueType = frame.recursive ? { type: "recursive", id: frame.id, body } : body;
      if (!frame.open && !t.isUnionType()) this.cache.set(t.id, value);
      return value;
    } finally { this.visiting.delete(t.id); }
  }

  async kind(types: readonly Type[], site: Site, optional = false): Promise<ValueType> {
    if (types.length === 1 && types[0].isUnionType() && !optional) return this.read(types[0], site);
    const values = new Map<string, ValueType>();
    let nullable = false;
    for (const type of types) for (const t of await members(type)) {
      if (optional && t.flags & F.Undefined) continue;
      if (t.flags & F.Null) { nullable = true; continue; }
      if (t.flags & F.Never && types.length > 1) continue;
      const value = await this.read(t, site);
      values.set(JSON.stringify(value), value);
    }
    if (!values.size) return nullable ? { type: "literal", literal: null } : { type: "undefined" };
    const union = [...values.values()];
    const switches = union.filter(t => t.type === "literal" && typeof t.literal === "boolean");
    if (switches.length === 2) {
      const at = union.indexOf(switches[0]);
      union.splice(union.indexOf(switches[1]), 1);
      union[at] = { type: "boolean", ...switches[0].names && { names: switches[0].names } };
    }
    let kind = union[0];
    if (union.length > 1) {
      if (union.every(value => value.type === "literal")) {
        const order = await writtenOrder(this.checker, site.at);
        const rank = (item: unknown) => order.includes(item) ? order.indexOf(item) : Infinity;
        union.sort((a, b) => {
          const position = rank(a.literal) - rank(b.literal);
          if (position) return position;
          if (typeof a.literal === "number" && typeof b.literal === "number") return a.literal - b.literal;
          return JSON.stringify(a.literal) < JSON.stringify(b.literal) ? -1 : 1;
        });
        kind = { type: "choice", union };
      } else kind = { type: "union", union };
    }
    return nullable ? { ...kind, nullable } : kind;
  }

  async constraint(t: Type, site: Site): Promise<ValueType> {
    const parts: ValueType[] = [];
    for (const arg of await members(t)) {
      const name = builtin(await arg.getSymbol());
      if (name !== "ArrayBuffer" && name !== "SharedArrayBuffer") return this.kind([t], site);
      parts.push({ type: "buffer", shared: name === "SharedArrayBuffer" });
    }
    return parts.length === 1 ? parts[0] : { type: "union", union: parts };
  }

  private async single(t: Type, site: Site): Promise<ValueType> {
    const checker = this.checker;
    if (t.flags & F.Undefined) return { type: "undefined" };
    if (t.flags & F.Any) fail(site, "needs a type. Use unknown for a value of any kind.");
    if (t.flags & F.Never) fail(site, "has no possible value. Check the base type of the control or give the list an element type.");
    if (t.flags & F.Unknown) return { type: "any" };
    if (t.flags & F.Number) return numeric;
    if (t.flags & F.String) return { type: "string" };
    if (t.flags & F.Boolean) return { type: "boolean" };
    const item = literal(t);
    if (item !== undefined) return { type: "literal", literal: item };
    if (t.flags & F.ESSymbolLike) fail(site, "cannot carry a symbol between nodes.");
    if (t.isTemplateLiteralType()) {
      const parts: ValueType[] = [];
      for (const arg of await t.getTypes()) parts.push(arg.flags & F.BigInt ? { type: "bigint" } : await this.kind([arg], site));
      return { type: "template", texts: t.texts, parts };
    }
    if (t.isIndexedAccessType()) {
      const index = await t.getIndexType(), id = await this.parameter(index);
      if (id === undefined) fail(site, "needs a type parameter as its index.");
      const object = await t.getObjectType(), bound = this.bounds[id];
      const keys = bound ? await members(bound) : [];
      let result: ValueType | undefined;
      for (const key of keys) {
        const name = literal(key);
        if (typeof name !== "string" && typeof name !== "number") fail(site, "needs a fixed set of keys.");
        const property = await object.getProperty(String(name));
        if (!property) fail(site, "has no property " + name + ".");
        const yes = await this.kind([await checker.getTypeOfSymbol(property)], site);
        result = result ? { type: "conditional", id, extends: { type: "literal", literal: name }, yes, no: result } : yes;
      }
      if (!result) fail(site, "needs a fixed set of keys.");
      return result;
    }
    if (t.isConditionalType()) {
      const [check, yes, no] = await Promise.all([t.getCheckType(), t.getTrueType(), t.getFalseType()]);
      const id = await this.parameter(check);
      if (id === undefined || (yes.flags | no.flags) & F.Never) return this.kind([yes, no], site);
      const branch = (type: Type) => this.kind([type], site);
      return { type: "conditional", id, extends: await this.constraint(await t.getExtendsType(), site), yes: await branch(yes), no: await branch(no) };
    }
    if (t.isSubstitutionType()) return this.kind([await t.getBaseType()], site);
    if (t.isTypeParameter()) {
      const id = await this.parameter(t);
      if (id === undefined) fail(site, "uses a type parameter outside the class or execute method.");
      return { type: "variable", id };
    }
    const symbol = await t.getSymbol(), alias = await t.getAliasSymbol();
    const name = builtin(symbol);
    if (name === "Promise" || name === "PromiseLike") fail(site, "cannot carry a promise. Await it in execute first.");
    if (name === "Date") return { type: "date" };
    if (name && native(name) && t.isTypeReference()) {
      const parts: ValueType[] = [];
      for (const arg of await checker.getTypeArguments(t)) {
        parts.push(typed.test(name) ? await this.constraint(arg, site) : await this.kind([arg], site));
      }
      if (typed.test(name)) return { type: "typed", array: name, parts };
      return { type: name.endsWith("Map") ? "map" : "set", parts, ...name.startsWith("Readonly") && { readonly: true } };
    }
    if (from(symbol, "core/types")) {
      if (symbol?.name === "Sound") return { type: "sound" };
      if (symbol?.name === "Picture" || symbol?.name === "PictureSource") return { type: "texture" };
    }
    if (from(alias, "core/types")) {
      if (alias?.name === "Color") return color;
      if (alias?.name === "Mesh") return this.mesh((await t.getAliasTypeArguments())[0], site);
      if (alias?.name === "Points") return { type: "points", items: await this.kind(await t.getAliasTypeArguments(), site) };
    }
    if (t.isTupleType()) {
      const components = await checker.getTypeArguments(t), target = await t.getTarget();
      const flags = target.elementFlags, rest = flags.findIndex(flag => flag & ElementFlags.Variable);
      if (components.length === 4 && rest < 0 && (await components[3].getProperties()).some(p => from(p, "core/types") && p.name.startsWith("__@alpha@")))
        return color;
      const parts: ValueType[] = [];
      for (const [i, part] of components.entries()) {
        const optional = !!(flags[i] & ElementFlags.Optional);
        const component = await this.kind([part], { ...site, path: site.path + "[" + i + "]" }, optional);
        parts.push(optional ? { type: "optional", optional: component } : component);
      }
      if (rest < 0 && parts.length && parts.every(p => p.type === "number" && !p.nullable && JSON.stringify(p) === JSON.stringify(parts[0])))
        return { ...parts[0], type: "vector", items: numeric, length: parts.length };
      return { type: "tuple", parts, ...target.readonly && { readonly: true }, ...rest >= 0 && { rest }, ...flags[rest] & ElementFlags.Variadic && { variadic: true } };
    }
    if (t.isTypeReference() && await checker.isArrayType(t)) {
      const sub = { ...site, path: site.path + "[]" };
      return { type: "array", items: await this.kind(await checker.getTypeArguments(t), sub) };
    }
    if (t.isIntersectionType()) {
      const { parts: bases, controls } = await markers(checker, t, site);
      for (const base of bases) {
        if (!base.isTypeReference()) continue;
        const symbol = await base.getSymbol();
        if (!from(symbol, "core/types")) continue;
        if (symbol?.name === "Corners") return this.mesh((await checker.getTypeArguments(base))[1], site);
        if (symbol?.name === "Listing") return { type: "points", items: await this.kind(await checker.getTypeArguments(base), site) };
      }
      if (!bases.length) fail(site, "needs a base type for the control.");
      if (bases.length === 1) return decorate(await this.kind(bases, site), controls, site);
      const variable = bases.find(part => part.isTypeParameter());
      if (variable) {
        for (const part of bases) if (part !== variable && await checker.typeToString(part) !== "{}")
          fail(site, "combines a type parameter and a record that cannot be resolved.");
        return decorate(await this.kind([variable], site), controls, site);
      }
      if (Object.keys(controls).length || bases.some(part => !part.isObjectType())) fail(site, "has incompatible controls or value types.");
    } else if (!t.isObjectType()) fail(site, "cannot use " + await checker.typeToString(t) + " as a value.");
    return this.record(t, site);
  }

  private async mesh(attributes: Type | undefined, site: Site): Promise<ValueType> {
    const mesh: Record<string, ValueType> = Object.create(null);
    if (attributes) for (const key of await attributes.getProperties()) {
      const column = await this.checker.getTypeOfSymbol(key);
      const holds = (await column.getProperties()).find(p => from(p, "core/types") && p.name.startsWith("__@holds@"));
      if (!holds) fail(site, "needs a number or vector type for mesh attribute " + key.name + ".");
      mesh[key.name] = await this.kind([await this.checker.getTypeOfSymbol(holds)], site);
    }
    return { type: "mesh", mesh };
  }

  private async record(t: Type, site: Site): Promise<ValueType> {
    const fields: Record<string, ValueType> = Object.create(null);
    const props = await t.getProperties(), keys = await t.getIndexInfos();
    if ((await t.getCallSignatures()).length || (await t.getConstructSignatures()).length) fail(site, "cannot contain a function.");
    if (keys.length > 1 || keys.some(k => !(k.keyType.flags & F.String))) fail(site, "needs text keys for its dictionary.");
    if (!props.length && !keys.length) fail(site, "has no readable fields. Use unknown for a value of any kind.");
    const transform = ["origin", "x", "y", "z"].every(key => props.some(p => p.name === key && from(p, "core/internal")));
    const name = transform ? (props.some(p => p.name === "z" && !(p.flags & SymbolFlags.Optional)) ? "3D" : "2D") + " transform"
      : await nameOf(this.checker, t, props);
    for (const p of props) {
      if (transform && p.name === "z" && (p.flags & SymbolFlags.Optional)) continue;
      const part = { path: site.path + "." + p.name, at: await declared(p) ?? site.at };
      if (p.flags & SymbolFlags.Method) fail(part, "is a method. Only data can travel between nodes.");
      if (p.name.startsWith("__@")) fail(part, "needs a text name instead of a symbol.");
      const optional = !!(p.flags & SymbolFlags.Optional);
      const kind = await this.kind([await this.checker.getTypeOfSymbol(p)], part, optional);
      fields[p.name] = optional ? { type: "optional", optional: kind } : kind;
    }
    const index = keys.length ? await this.kind([keys[0].valueType], { ...site, path: site.path + "[key]" }) : undefined;
    if (name === "drawing" || name === "path") return { type: name, fields, name };
    return { type: transform ? "transform" : "struct", fields, ...name && { name }, ...index && { index } };
  }
}
