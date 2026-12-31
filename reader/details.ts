import { SymbolFlags, TypeFlags as F, type Checker, type IntersectionType, type Symbol, type Type } from "typescript/async";
import {
  SyntaxKind, isCallExpression, isIndexedAccessTypeNode, isMappedTypeNode, isParameterDeclaration, isParenthesizedTypeNode,
  isPropertyAssignment, isPropertyDeclaration, isSpreadElement,
  isPropertySignatureDeclaration, isTypeAliasDeclaration, isTypeOperatorNode, isTypeParameterDeclaration, isTypeReferenceNode, isUnionTypeNode,
  type Node, type TypeNode,
} from "typescript/ast";
import type { Declaration, ValueType } from "../src/signatures.ts";

export class NodeError extends Error {
  file: string;
  line: number;
  column: number;
  constructor(at: Node, message: string) {
    super(message);
    const file = at.getSourceFile(), point = file.getLineAndCharacterOfPosition(at.getStart(file));
    this.file = file.fileName;
    this.line = point.line + 1;
    this.column = point.character + 1;
  }
}

export interface Site { at: Node; path: string }
export function fail({ at, path }: Site, message: string): never {
  throw new NodeError(at, path + " " + message);
}
export const declared = async (symbol: Symbol) => (symbol.valueDeclaration ?? symbol.declarations[0])?.resolve();
export const origin = (symbol: Symbol | undefined) => symbol?.declarations[0]?.path.replaceAll("\\", "/").replace(/\.d\.ts$/, ".ts");
export const from = (symbol: Symbol | undefined, module: string) => {
  const path = origin(symbol);
  return path?.endsWith("/libraries/" + module + ".ts") || path?.endsWith("/@gemma/" + module + ".ts");
};

export async function words(checker: Checker, symbol: Symbol): Promise<Pick<Declaration, "label" | "help">> {
  const [help, tags] = await Promise.all([symbol.getDocumentationComment(checker), symbol.getJsDocTags(checker)]);
  const label = tags.find(tag => tag.name === "label");
  return { ...help && { help }, ...label && { label: label.text ?? "" } };
}

export async function mappedHelp(row: Type, help: Map<string, string>) {
  if (row.isIntersectionType()) {
    for (const part of await row.getTypes()) await mappedHelp(part, help);
  } else if (row.isMappedType()) {
    const symbol = await row.getSymbol(), node = symbol && await declared(symbol);
    if (!node || !isMappedTypeNode(node)) return;
    const text = /^\{\s*\/\*\*\s*([^\n]+?)\s*\*\//.exec(node.getText())?.[1];
    if (text) for (const key of await row.getProperties()) help.set(key.name, text);
  }
}

export function literal(t: Type) {
  if (t.isStringLiteralType() || t.isNumberLiteralType() || t.isBooleanLiteralType()) return t.value;
}

export async function writtenOrder(checker: Checker, at: Node) {
  const seen = new Set<Node>(), order: unknown[] = [];
  async function visit(node?: TypeNode) {
    if (!node || seen.has(node)) return;
    seen.add(node);
    if (isParenthesizedTypeNode(node)) return visit(node.type);
    if (isUnionTypeNode(node)) {
      for (const part of node.types) await visit(part);
    } else if (isTypeReferenceNode(node)) {
      let sym = await checker.getSymbolAtLocation(node.typeName);
      if (sym && sym.flags & SymbolFlags.Alias) sym = await checker.getAliasedSymbol(sym);
      const alias = sym && await declared(sym);
      if (alias && isTypeAliasDeclaration(alias)) await visit(alias.type);
    } else if (isIndexedAccessTypeNode(node)) {
      const tuple = await checker.getTypeFromTypeNode(node.objectType);
      if (tuple.isTupleType()) for (const item of await checker.getTypeArguments(tuple)) order.push(literal(item));
    } else if (isTypeOperatorNode(node) && node.operator === SyntaxKind.KeyOfKeyword) {
      for (const prop of await (await checker.getTypeFromTypeNode(node.type)).getProperties()) order.push(prop.name);
    } else order.push(literal(await checker.getTypeFromTypeNode(node)));
  }
  if (isTypeParameterDeclaration(at)) await visit(at.constraint);
  if (isPropertyDeclaration(at) || isPropertySignatureDeclaration(at) || isParameterDeclaration(at)) await visit(at.type);
  if (isPropertyAssignment(at) && isCallExpression(at.initializer)) {
    for (const arg of at.initializer.arguments) {
      if (isSpreadElement(arg)) {
        const tuple = await checker.getTypeAtLocation(arg.expression);
        if (tuple.isTupleType()) for (const item of await checker.getTypeArguments(tuple)) order.push(literal(item));
      } else order.push(literal(await checker.getTypeAtLocation(arg)));
    }
  }
  return order;
}

type Controls = Partial<Pick<ValueType, "min" | "max" | "unit" | "step" | "span" | "names" | "language">> & {
  address?: string; save?: boolean; several?: number;
};

export async function markers(checker: Checker, type: IntersectionType, site: Site) {
  const parts: Type[] = [], controls: Controls = {};
  for (const part of await type.getTypes()) {
    if (!from(await part.getSymbol(), "core/marks")) {
      parts.push(part);
      continue;
    }
    const [mark] = await part.getProperties();
    const shape = await (await checker.getTypeOfSymbol(mark)).getNonNullableType();
    for (const key of await shape.getProperties()) {
      const value = await checker.getTypeOfSymbol(key);
      if (value.flags & F.Undefined) continue;
      if (Object.hasOwn(controls, key.name)) fail(site, "specifies " + key.name + " twice.");
      const item = literal(value);
      if (key.name === "names" || key.name === "span") {
        if (!value.isTupleType()) fail(site, "needs a fixed list of names or limits.");
        const entries = (await checker.getTypeArguments(value)).map(literal);
        if (key.name === "names" && entries.every(e => typeof e === "string")) controls.names = entries;
        else if (key.name === "span" && entries.every(e => typeof e === "number") && entries[0] < entries[1]) controls.span = [entries[0], entries[1]];
        else fail(site, "needs literal names or increasing slider limits.");
      } else if (item === undefined) fail(site, "needs a literal value for " + key.name + ".");
      else Object.assign(controls, { [key.name]: key.name === "save" ? item === "save" : item });
    }
  }
  return { parts, controls };
}

export function decorate(kind: ValueType, controls: Controls, site: Site): ValueType {
  const { address, save, several, names, min, max, step, span, unit, language } = controls;
  if (several !== undefined) fail(site, "can only grow at an input or output.");
  if (min !== undefined || max !== undefined || step !== undefined || span || unit !== undefined) {
    if (kind.type !== "number" && kind.type !== "vector") fail(site, "needs a number or vector for numeric controls.");
    if (min !== undefined && max !== undefined && min > max) fail(site, "has a minimum greater than its maximum.");
    if (step !== undefined && step <= 0) fail(site, "needs a positive step.");
  }
  if (names) {
    const count = kind.type === "boolean" || kind.type === "literal" && typeof kind.literal === "boolean" ? 2 : kind.type === "vector" && kind.length;
    if (!count || count !== names.length) fail(site, count ? "needs exactly " + count + " names." : "can only name parts of a switch or a vector.");
  }
  if (language !== undefined && kind.type !== "string") fail(site, "needs text for a language.");
  if (address !== undefined) {
    if (kind.type !== "string" || language !== undefined) fail(site, "needs a text address.");
    return { type: "address", address, ...save && { save } };
  }
  return { ...kind, ...controls };
}
