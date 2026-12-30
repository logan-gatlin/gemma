import { SymbolFlags, TypeFlags as F, type Checker, type Signature, type Symbol, type Type } from "typescript/async";
import {
  ModifierFlags as M, SyntaxKind, getCombinedModifierFlags, isArrayLiteralExpression, isAssertionExpression,
  isClassDeclaration, isClassExpression, isIdentifier, isMethodDeclaration, isNumericLiteral, isObjectLiteralExpression,
  isParameterDeclaration, isParenthesizedExpression, isPrefixUnaryExpression, isPrivateIdentifier, isPropertyAssignment,
  isPropertyDeclaration, isSatisfiesExpression, isStringLiteral, type Expression, type Node, type SourceFile,
} from "typescript/ast";
import type { Declaration, Declarations, NodeSignature, ValueType } from "../src/signatures.ts";
import { declared, fail, mappedHelp, words, type Site } from "./details.ts";
import { alternatives, element, Types } from "./types.ts";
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
  if (args.length > 1 || call.hasRestParameter) fail(site, "takes at most one parameter.");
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

async function local(types: Types, key: Symbol, argument: boolean): Promise<Declaration | undefined> {
  const at = await declared(key);
  if (!at || !isParameterDeclaration(at) && !isPropertyDeclaration(at)) return;
  const site = { at, path: key.name };
  if (argument) {
    if (!isParameterDeclaration(at) || !isIdentifier(at.name) || at.dotDotDotToken) fail(site, "needs one named constructor parameter.");
    if (!at.questionToken && !at.initializer) fail(site, "needs a default or a question mark in the constructor.");
  } else {
    if (isParameterDeclaration(at) || getCombinedModifierFlags(at) & (hidden | M.Readonly) || isPrivateIdentifier(at.name) || key.name.startsWith("__@")) return;
    if (!at.type && !at.initializer) return;
  }
  const t = await types.checker.getTypeOfSymbol(key);
  if (!argument && (await t.getCallSignatures()).length) return;
  if (!argument && !t.isTupleType() && !await types.checker.isArrayType(t) && (t.isTypeReference() || t.isClassOrInterface()) && (await t.getProperties()).some(p => p.flags & SymbolFlags.Method)) return;
  const omitted = isParameterDeclaration(at) && !!at.questionToken || optional(key);
  const kind = await types.kind([t], site, omitted || argument && !!at.initializer);
  if (at.initializer) initial(site, kind, at.initializer);
  if (argument && ["texture", "sound", "points", "mesh", "variable"].includes(kind.type)) fail(site, "needs a value that can be saved in a project.");
  return { kind, ...omitted && { optional: true }, ...at.initializer && { initialized: true }, ...await words(types.checker, key) };
}

function checkGap(kind: ValueType, site: Site) {
  if (!kind.nullable && kind.type !== "any") fail(site, "needs to accept null for a gap in a cable.");
  for (const member of kind.type === "union" ? kind.union : [kind]) {
    if (member.type === "array") checkGap(member.items, { ...site, path: site.path + "[]" });
  }
}

async function ports(types: Types, rows: readonly Type[], site: Site, inputs: boolean) {
  const declarations = empty(), seen = new Map<string, Symbol[]>(), help = new Map<string, string>(), checker = types.checker;
  let first = true;
  for (const row of rows) for (const branch of await alternatives(row)) {
    if (!inputs && branch.flags & F.Never) continue;
    if (!branch.isObjectType() && !branch.isIntersectionType() || branch.isTupleType() || await checker.isArrayType(branch)
      || (await branch.getIndexInfos()).length || (await branch.getCallSignatures()).length)
      fail(site, "must be a record with fixed names for every row.");
    if (first) await mappedHelp(branch, help);
    const properties = await branch.getProperties();
    for (const p of properties) {
      const at = await declared(p) ?? site.at;
      if (!inputs && optional(p)) fail({ at, path: p.name }, "must be present in every output row. Use null for a gap.");
      if (p.name.startsWith("__@") || p.flags & SymbolFlags.Method) fail({ at, path: p.name }, "must be a named data field.");
      if (first) seen.set(p.name, []);
      if (!seen.has(p.name)) fail({ at, path: p.name }, "is missing from another row.");
      seen.get(p.name)!.push(p);
    }
    if (properties.length !== seen.size) {
      const missing = [...seen.keys()].find(key => !properties.some(p => p.name === key))!;
      fail({ ...site, path: missing }, "is missing from another row.");
    }
    first = false;
  }
  for (const [name, symbols] of seen) {
    const [p] = symbols, field = { at: await declared(p) ?? site.at, path: name };
    const omitted = optional(p);
    if (symbols.some(s => optional(s) !== omitted)) fail(field, "must have the same omission rule on every row.");
    const data = await types.port(await checker.getTypeOfSymbol(symbols), field, omitted, inputs);
    if (inputs) checkGap(data.kind, field);
    declarations[name] = { ...data, ...omitted && { optional: true }, ...help.has(name) && { help: help.get(name) }, ...await words(checker, p) };
  }
  for (const [prefix, port] of Object.entries(declarations)) if (port.several) {
    for (const [name, [symbol]] of seen) {
      const suffix = name.slice(prefix.length);
      if (name.startsWith(prefix) && /^(0|[1-9][0-9]*)$/.test(suffix) && Number(suffix) <= 0xffffffff)
        fail({ at: await declared(symbol) ?? site.at, path: name }, "is reserved for a numbered socket of " + prefix + ".");
    }
  }
  return declarations;
}

async function results(types: Types, call: Signature, input: Type | undefined, site: Site, mode: NodeSignature["execute"]) {
  const checker = types.checker, returned = await call.getReturnType();
  let lists: Type[];
  if (mode === "generator") {
    if (!returned.isTypeReference() || (await returned.getSymbol())?.name !== "AsyncGenerator") fail(site, "must return an async generator of result lists.");
    const [yielded, final, next] = await checker.getTypeArguments(returned);
    if (!next || input && !await checker.isTypeAssignableTo(input, next)) fail(site, "must accept the current input list after every yield.");
    lists = [yielded, final];
  } else {
    const value = await checker.getAwaitedType(returned);
    if (!value || mode === "sync" && value.id !== returned.id) fail(site, "needs async to return a promise.");
    lists = [value];
  }
  const rows: Type[] = [];
  for (const list of lists) for (const part of await alternatives(list)) rows.push(await element(checker, part, site));
  return ports(types, rows, { ...site, path: "The result" }, false);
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
  const args = empty(), fields = empty();
  for (const parameter of await call.getParameters()) {
    const entry = await local(types, parameter, true);
    if (!entry) fail({ at, path: parameter.name }, "needs one named constructor parameter.");
    args[parameter.name] = entry;
  }
  for (const member of await instance.getProperties()) {
    const entry = await local(types, member, false);
    if (entry) fields[member.name] = entry;
  }
  const result: NodeSignature = { args, fields, inputs: empty(), outputs: empty(), execute: "none", variables: types.variables };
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
      const name = parameter && isIdentifier(parameter.name) ? parameter.name.text : "rows";
      fail({ at: parameter ?? run.node, path: name }, "needs a type. Add JSDoc above execute, for example /** @param {{ value: number | null }[]} " + name + " */");
    }
    const row = await element(checker, run.input, run.site);
    if (display?.input && !await checker.isTypeAssignableTo(row, display.input)) fail(display.site, "must accept a row from execute.");
    result.inputs = await ports(types, [row], { ...run.site, path: "The input" }, true);
    for (const [key, port] of Object.entries(result.inputs)) {
      const symbol = await row.getProperty(key), local = await instance.getProperty(key);
      const site = { at: symbol && await declared(symbol) || run.node, path: key };
      if (args[key]) fail(site, "is already a constructor argument.");
      if (!fields[key] || !local || !symbol) continue;
      const actual = await checker.getTypeOfSymbol(local);
      if (!await checker.isTypeAssignableTo(actual, await checker.getTypeOfSymbol(symbol))) {
        if (port.several || port.kind.type !== "variable") fail(site, "has an incompatible local field.");
        const bound = types.bounds[port.kind.id];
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
  result.outputs = await results(types, run.call, run.input, run.site, result.execute);
  return result;
}
