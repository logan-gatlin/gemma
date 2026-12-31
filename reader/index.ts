import { SymbolFlags, TypeFlags as F, type Checker, type Signature, type Symbol, type Type } from "typescript/async";
import {
  ModifierFlags as M, SyntaxKind, getCombinedModifierFlags, isArrayLiteralExpression, isAssertionExpression,
  isClassDeclaration, isClassExpression, isIdentifier, isMethodDeclaration, isNumericLiteral, isObjectLiteralExpression,
  isParameterDeclaration, isParenthesizedExpression, isPrefixUnaryExpression, isPrivateIdentifier, isPropertyAssignment,
  isPropertyDeclaration, isSatisfiesExpression, isStringLiteral, type Expression, type Node, type SourceFile,
} from "typescript/ast";
import type { Declaration, Declarations, NodeSignature, Side, SlotDecl, ValueType } from "../src/signatures.ts";
import { declared, fail, from, mappedHelp, NodeError, words, type Site } from "./details.ts";
import { builtin, native, Types } from "./types.ts";
export { NodeError } from "./details.ts";

const hidden = M.Private | M.Protected;
const empty = (): Declarations => Object.create(null);
const optional = (p: Symbol) => !!(p.flags & SymbolFlags.Optional);

async function constructorOf(file: SourceFile, checker: Checker) {
  const site = { at: file, path: "The node" };
  const module = await checker.getSymbolOfSourceFile(file.fileName);
  let symbol = module && (await checker.getExportsOfModule(module)).find(s => s.name === "default");
  if (!symbol) fail(site, "needs a default export.");
  if (symbol.flags & SymbolFlags.Alias) symbol = await checker.getAliasedSymbol(symbol);
  const type = await checker.getTypeOfSymbol(symbol);
  const owner = await type.getSymbol();
  const at = owner && await declared(owner);
  if (!at || !isClassDeclaration(at) && !isClassExpression(at)) fail(site, "must export a class as its default.");
  const signatures = await type.getConstructSignatures(), [call] = signatures;
  const ctor = await call?.declaration?.resolve();
  if (signatures.length !== 1 || call.isAbstract || ctor && getCombinedModifierFlags(ctor) & hidden)
    fail({ at: ctor ?? at, path: "The class" }, "needs one public constructor.");
  for (const key of ["execute", "display"]) if (await type.getProperty(key)) fail({ at, path: key }, "must be an instance method.");
  return { call, at, instance: await call.getReturnType() };
}

async function method(checker: Checker, instance: Type, key: string, at: Node) {
  const symbol = await instance.getProperty(key);
  if (!symbol) return;
  const node = await declared(symbol);
  const site = { at: node ?? at, path: key };
  const calls = await (await checker.getTypeOfSymbol(symbol)).getCallSignatures();
  if (optional(symbol) || !node || !isMethodDeclaration(node) || getCombinedModifierFlags(node) & hidden || calls.length !== 1)
    fail(site, "must be one public method.");
  const [call] = calls, args = await call.getParameters();
  if (args.length > (key === "display" ? 2 : 1) || call.hasRestParameter) fail(site, key === "display" ? "takes at most two parameters." : "takes at most one parameter.");
  const input = args.length ? await checker.getTypeOfSymbol(args[0]) : undefined;
  return { call, input, node, site };
}

function initial(site: Site, kind: ValueType, value: Expression) {
  if (isParenthesizedExpression(value) || isAssertionExpression(value) || isSatisfiesExpression(value)) {
    initial(site, kind, value.expression);
    return;
  }
  if (kind.type === "optional") {
    initial(site, kind.optional, value);
    return;
  }
  if ((kind.type === "array" || kind.type === "vector") && isArrayLiteralExpression(value)) {
    const component: ValueType = kind.type === "vector" ? { type: "number", min: kind.min, max: kind.max } : kind.items;
    value.elements.forEach((item, index) => initial({ ...site, path: site.path + "[" + index + "]" }, component, item));
    return;
  }
  if (kind.type === "struct" && isObjectLiteralExpression(value)) {
    for (const property of value.properties) {
      if (!isPropertyAssignment(property) || !(isIdentifier(property.name) || isStringLiteral(property.name))) continue;
      const key = property.name.text, type = kind.fields[key] ?? kind.index;
      if (type) initial({ ...site, path: site.path + "." + key }, type, property.initializer);
    }
    return;
  }
  let n: number;
  if (isNumericLiteral(value)) n = Number(value.text);
  else if (isPrefixUnaryExpression(value) && value.operator === SyntaxKind.MinusToken && isNumericLiteral(value.operand))
    n = -Number(value.operand.text);
  else return;
  if (!Number.isFinite(n) || kind.min !== undefined && n < kind.min || kind.max !== undefined && n > kind.max)
    fail({ ...site, at: value }, "starts outside its range.");
}

async function slot(types: Types, value: Type, site: Site): Promise<SlotDecl | undefined> {
  const parts = value.isUnionType() ? (await value.getTypes()).filter(t => !(t.flags & F.Undefined)) : [value];
  if (parts.length !== 1 || !parts[0].isTypeReference()) return;
  const rack = await types.checker.isArrayType(parts[0]);
  const node = rack ? (await types.checker.getTypeArguments(parts[0]))[0] : parts[0];
  if (!node.isTypeReference()) return;
  const symbol = await node.getSymbol();
  if (symbol?.name !== "Node" || !from(symbol, "core/index")) return;
  const [input, output] = await types.checker.getTypeArguments(node);
  async function side(type: Type, inputs: boolean): Promise<Side> {
    const row = await types.parameter(type);
    if (row !== undefined) return { row };
    return { ports: await ports(types, type, { ...site, path: site.path + (inputs ? " inputs" : " outputs") }, inputs) };
  }
  return { rack, inputs: await side(input, true), outputs: await side(output, false) };
}

async function local(types: Types, key: Symbol, slots?: NodeSignature["slots"]): Promise<Declaration | undefined> {
  const at = await declared(key);
  if (!at || !isParameterDeclaration(at) && !isPropertyDeclaration(at)) return;
  const site = { at, path: key.name };
  const argument = !slots;
  if (argument) {
    if (!isParameterDeclaration(at) || !isIdentifier(at.name) || at.dotDotDotToken) fail(site, "needs one named constructor parameter.");
    if (!at.questionToken && !at.initializer) fail(site, "needs a default or a question mark in the constructor.");
  } else {
    if (isParameterDeclaration(at) || getCombinedModifierFlags(at) & hidden || isPrivateIdentifier(at.name) || key.name.startsWith("__@")) return;
    if (!at.type && !at.initializer) return;
  }
  const t = await types.checker.getTypeOfSymbol(key);
  if (slots) {
    const child = await slot(types, t, site);
    if (child) {
      slots[key.name] = child;
      return;
    }
    if (getCombinedModifierFlags(at) & M.Readonly || (await t.getCallSignatures()).length) return;
  }
  const special = native(builtin(await t.getSymbol()) ?? "");
  if (!argument && !special && !t.isTupleType() && !await types.checker.isArrayType(t) && (t.isTypeReference() || t.isClassOrInterface()) && (await t.getProperties()).some(p => p.flags & SymbolFlags.Method)) return;
  const omitted = isParameterDeclaration(at) && !!at.questionToken || optional(key);
  let kind: ValueType;
  try { kind = await types.kind([t], site, omitted || argument && !!at.initializer); }
  catch (error) {
    if (!argument && special && !at.type && error instanceof NodeError) return;
    throw error;
  }
  if (at.initializer) initial(site, kind, at.initializer);
  if (argument && ["texture", "sound", "points", "mesh", "variable", "map", "set", "typed", "date", "buffer"].includes(kind.type)) fail(site, "needs a value that can be saved in a project.");
  return { kind, ...omitted && { optional: true }, ...at.initializer && { initialized: true }, ...await words(types.checker, key) };
}

async function record(type: Type, site: Site, inputs: boolean) {
  const parts = type.isUnionType() ? await type.getTypes() : [type];
  const rows = inputs ? parts : parts.filter(t => !(t.flags & (F.Undefined | F.Void | F.Never)));
  if (rows.length > 1) fail(site, "must be one record with unions inside its fields.");
  return rows[0];
}

function combine(a: Declarations, b: Declarations, site: Site, join: (yes: ValueType, no: ValueType) => ValueType) {
  for (const name of new Set([...Object.keys(b), ...Object.keys(a)])) {
    if (!a[name] || !b[name]) fail({ ...site, path: name }, "is missing from another row.");
    const left = a[name], right = b[name];
    if (JSON.stringify(left.several) !== JSON.stringify(right.several)) fail({ ...site, path: name }, "needs the same number of sockets in both rows.");
    const acceptsEmpty = (port: Declaration) => port.optional || port.absent;
    if (acceptsEmpty(left) && acceptsEmpty(right)) left.kind = join(left.kind, right.kind);
    else {
      const value = (port: Declaration): ValueType => acceptsEmpty(port) ? { type: "union", union: [port.kind, { type: "undefined" }] } : port.kind;
      left.kind = join(value(left), value(right));
      delete left.optional;
      delete left.absent;
    }
  }
  return a;
}

async function ports(types: Types, type: Type, site: Site, inputs: boolean): Promise<Declarations> {
  const declarations = empty(), help = new Map<string, string>(), checker = types.checker;
  const row = await record(type, site, inputs);
  if (!row) return declarations;
  if (row.isConditionalType()) {
    const id = await types.parameter(await row.getCheckType());
    if (id === undefined) fail(site, "needs a type parameter to choose a record.");
    const target = await types.constraint(await row.getExtendsType(), site);
    const yes = await record(await row.getTrueType(), site, inputs), no = await record(await row.getFalseType(), site, inputs);
    if (!yes) return no ? ports(types, no, site, inputs) : declarations;
    if (!no) return ports(types, yes, site, inputs);
    return combine(await ports(types, yes, site, inputs), await ports(types, no, site, inputs), site,
      (yes, no) => ({ type: "conditional", id, extends: target, yes, no }));
  }
  if (!row.isObjectType() && !row.isIntersectionType() || row.isTupleType() || await checker.isArrayType(row)
    || (await row.getIndexInfos()).length || (await row.getCallSignatures()).length)
    fail(site, "must be one record with fixed names.");
  await mappedHelp(row, help);
  const properties = await row.getProperties();
  for (const p of properties) {
    const name = p.name, field = { at: await declared(p) ?? site.at, path: name };
    if (name.startsWith("__@") || p.flags & SymbolFlags.Method) fail(field, "must be a named data field.");
    const data = await types.port([await checker.getTypeOfSymbol(p)], field, optional(p), inputs);
    declarations[name] = { ...data, ...help.has(name) && { help: help.get(name) }, ...await words(checker, p) };
  }
  for (const [prefix, port] of Object.entries(declarations)) if (port.several) {
    for (const symbol of properties) {
      const name = symbol.name, suffix = name.slice(prefix.length);
      if (name.startsWith(prefix) && /^(0|[1-9][0-9]*)$/.test(suffix) && Number(suffix) <= 0xffffffff)
        fail({ at: await declared(symbol) ?? site.at, path: name }, "is reserved for a numbered socket of " + prefix + ".");
    }
  }
  return declarations;
}

async function whole(types: Types, type: Type, signature: NodeSignature) {
  const id = await types.parameter(type);
  if (id !== undefined && Object.values(signature.slots).some(slot =>
    [slot.inputs, slot.outputs].some(side => "row" in side && side.row === id))) return id;
}

async function results(types: Types, call: Signature, input: Type | undefined, site: Site, signature: NodeSignature) {
  const mode = signature.execute;
  const checker = types.checker, returned = await call.getReturnType();
  let results: Type[];
  if (mode === "generator") {
    if (!returned.isTypeReference() || (await returned.getSymbol())?.name !== "AsyncGenerator") fail(site, "must return an async generator of result records.");
    const [yielded, final, next] = await checker.getTypeArguments(returned);
    if (!next || input && !await checker.isTypeAssignableTo(input, next)) fail(site, "must accept the current input record after every yield.");
    results = [yielded, final];
  } else if (mode === "sync") {
    results = [returned];
  } else {
    const value = await checker.getAwaitedType(returned);
    if (!value) fail(site, "needs async to return a promise.");
    results = [value];
  }
  const rows: Type[] = [], output = { ...site, path: "The result" };
  for (const result of results) {
    const part = await record(result, output, false);
    if (part && part.id !== rows[0]?.id) rows.push(part);
  }
  if (rows.length === 1) {
    const row = await whole(types, rows[0], signature);
    if (row !== undefined) {
      signature.outputRow = row;
      return;
    }
  }
  if (mode === "sync" && (await checker.getAwaitedType(returned))?.id !== returned.id) fail(site, "needs async to return a promise.");
  if (!rows.length) return;
  signature.outputs = await ports(types, rows[0], output, false);
  if (rows.length > 1) combine(signature.outputs, await ports(types, rows[1], output, false), output,
    (a, b) => JSON.stringify(a) === JSON.stringify(b) ? a : { type: "union", union: [a, b] });
}

function controls(value: ValueType, port: ValueType, site: Site): ValueType {
  if (port.type === "address" && value.type === "string" && !value.language)
    return { ...value, type: "address", address: port.address, ...port.save && { save: true } };
  if (value.type !== port.type) return value;
  const merged = { ...value };
  for (const key of ["min", "max", "unit", "step", "names", "span", "language"] as const) {
    if (port[key] === undefined) continue;
    if (value[key] !== undefined && JSON.stringify(port[key]) !== JSON.stringify(value[key]))
      fail(site, "has different controls on the input and the local field.");
    Object.assign(merged, { [key]: port[key] });
  }
  if (merged.min !== undefined && merged.max !== undefined && merged.min > merged.max) fail(site, "has a minimum greater than its maximum.");
  return merged;
}

export async function readNode(file: SourceFile, checker: Checker): Promise<NodeSignature> {
  const { call, instance, at } = await constructorOf(file, checker);
  const types = new Types(checker);
  await types.bind(call, { at, path: "The class" });
  const args = empty(), fields = empty(), slots: NodeSignature["slots"] = Object.create(null);
  for (const parameter of await call.getParameters()) {
    const entry = await local(types, parameter);
    if (!entry) fail({ at, path: parameter.name }, "needs one named constructor parameter.");
    args[parameter.name] = entry;
  }
  for (const member of await instance.getProperties()) {
    const entry = await local(types, member, slots);
    if (entry) fields[member.name] = entry;
  }
  const result: NodeSignature = { args, fields, slots, inputs: empty(), outputs: empty(), execute: "none", variables: types.variables };
  const run = await method(checker, instance, "execute", at);
  const display = await method(checker, instance, "display", at);
  if (!run) return result;
  const async = !!(getCombinedModifierFlags(run.node) & M.Async);
  if (!async && run.node.asteriskToken) fail(run.site, "needs async to use yield.");
  result.execute = run.node.asteriskToken ? "generator" : async ? "async" : "sync";
  await types.bind(run.call, run.site);
  if (run.input) {
    if (run.input.flags & F.Any && /\.[cm]?jsx?$/i.test(run.node.getSourceFile().fileName)) {
      const parameter = run.node.parameters[0];
      const name = parameter && isIdentifier(parameter.name) ? parameter.name.text : "row";
      fail({ at: parameter ?? run.node, path: name }, "needs a type. Add JSDoc above execute, for example /** @param {{ value: number }} " + name + " */");
    }
    const row = run.input;
    if (display?.input && !await checker.isTypeAssignableTo(row, display.input)) fail(display.site, "must accept a row from execute.");
    const inputRow = await whole(types, row, result);
    if (inputRow !== undefined) result.inputRow = inputRow;
    else result.inputs = await ports(types, row, { ...run.site, path: "The input" }, true);
    for (const [key, port] of Object.entries(result.inputs)) {
      const symbol = await row.getProperty(key), local = await instance.getProperty(key);
      const site = { at: symbol && await declared(symbol) || run.node, path: key };
      if (args[key]) fail(site, "is already a constructor argument.");
      if (!fields[key] || !local || !symbol) continue;
      const actual = await checker.getTypeOfSymbol(local);
      if (!await checker.isTypeAssignableTo(actual, await checker.getTypeOfSymbol(symbol))) {
        const id = port.several?.id ?? (port.kind.type === "variable" ? port.kind.id : undefined);
        if (id === undefined) fail(site, "has an incompatible local field.");
        const bound = types.bounds[id];
        if (bound && !await checker.isTypeAssignableTo(port.kind.nullable ? await actual.getNonNullableType() : actual, bound))
          fail(site, "has an incompatible local field.");
      }
      const declaration = await declared(local);
      if (declaration && isPropertyDeclaration(declaration) && declaration.initializer) initial(site, port.kind, declaration.initializer);
      const value = fields[key].kind;
      fields[key].kind = port.several && value.type === "array"
        ? { ...value, items: controls(value.items, port.kind, site) }
        : controls(value, port.kind, site);
      port.field = key;
    }
  }
  await results(types, run.call, run.input, run.site, result);
  return result;
}
