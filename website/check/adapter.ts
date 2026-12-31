import ts from "typescript6";

const site = (node: ts.Node) => ({ path: node.getSourceFile().fileName, resolve: () => node });
const symbol = (s: ts.Symbol) => ({
  symbol: s, flags: s.flags, name: s.name, declarations: (s.declarations ?? []).map(site),
  valueDeclaration: s.valueDeclaration && site(s.valueDeclaration),
  getDocumentationComment: ({ checker }: Adapter) => ts.displayPartsToString(s.getDocumentationComment(checker)),
  getJsDocTags: ({ checker }: Adapter) => s.getJsDocTags(checker).map(tag => ({ name: tag.name, text: ts.displayPartsToString(tag.text) })),
});
type Symbol = ReturnType<typeof symbol>;

const mapped = (t: ts.Type) => !!(t.flags & ts.TypeFlags.Object && (t as ts.ObjectType).objectFlags & ts.ObjectFlags.Mapped);
function properties(t: ts.Type) {
  const fields = t.getProperties();
  const parent = fields[0]?.declarations?.[0]?.parent;
  if (!parent || !mapped(t) || !fields.every(field => field.declarations?.[0]?.parent === parent)) return fields;
  return [...fields].sort((a, b) => a.declarations![0].pos - b.declarations![0].pos);
}

export function adapter(program: ts.Program) {
  const checker = program.getTypeChecker();
  const signature = (s: ts.Signature) => ({
    declaration: s.declaration && site(s.declaration),
    isAbstract: !!(s.declaration && ts.getCombinedModifierFlags(s.declaration) & ts.ModifierFlags.Abstract),
    hasRestParameter: s.declaration && ts.hasRestParameter(s.declaration),
    getTypeParameters: () => (s.typeParameters ?? []).map(type),
    getParameters: () => s.parameters.map(symbol),
    getReturnType: () => type(s.getReturnType()),
  });

  const conditional = (t: ts.ConditionalType, yes: boolean) => {
    checker.typeToString(t, undefined, ts.TypeFormatFlags.InTypeAlias);
    return type((yes ? t.resolvedTrueType : t.resolvedFalseType) ?? checker.getTypeFromTypeNode(yes ? t.root.node.trueType : t.root.node.falseType));
  };
  const type = (t: ts.Type) => ({
    type: t, flags: t.flags, id: (t as ts.Type & { id: number }).id,
    value: t.isLiteral() ? t.value : !!(t.flags & ts.TypeFlags.BooleanLiteral) && checker.typeToString(t) === "true",
    getSymbol: () => t.symbol && symbol(t.symbol),
    getAliasSymbol: () => t.aliasSymbol && symbol(t.aliasSymbol),
    getAliasTypeArguments: () => (t.aliasTypeArguments ?? []).map(type),
    getProperties: () => properties(t).map(symbol),
    getProperty: (key: string) => { const found = t.getProperty(key); return found && symbol(found); },
    getIndexInfos: () => checker.getIndexInfosOfType(t).map(index => ({ keyType: type(index.keyType), valueType: type(index.type) })),
    getCallSignatures: () => t.getCallSignatures().map(signature),
    getConstructSignatures: () => t.getConstructSignatures().map(signature),
    getNonNullableType: () => type(t.getNonNullableType()),
    getTarget: () => (t as ts.TypeReference).target,
    getTypes: () => (t as ts.UnionOrIntersectionType).types.map(type),
    getCheckType: () => type((t as ts.ConditionalType).checkType),
    getExtendsType: () => type((t as ts.ConditionalType).extendsType),
    isSubstitutionType: () => !!(t.flags & ts.TypeFlags.Substitution),
    getBaseType: () => type((t as ts.SubstitutionType).baseType),
    getTrueType: () => conditional(t as ts.ConditionalType, true),
    getFalseType: () => conditional(t as ts.ConditionalType, false),
    isObjectType: () => !!(t.flags & ts.TypeFlags.Object),
    isMappedType: () => mapped(t),
    isTypeReference: () => !!(t.flags & ts.TypeFlags.Object && (t as ts.ObjectType).objectFlags & ts.ObjectFlags.Reference),
    isUnionType: () => t.isUnion(),
    isIntersectionType: () => t.isIntersection(),
    isIndexedAccessType: () => !!(t.flags & ts.TypeFlags.IndexedAccess),
    getIndexType: () => type((t as ts.IndexedAccessType).indexType),
    getObjectType: () => type((t as ts.IndexedAccessType).objectType),
    isConditionalType: () => !!(t.flags & ts.TypeFlags.Conditional),
    isTypeParameter: () => t.isTypeParameter(),
    isClassOrInterface: () => t.isClassOrInterface(),
    isTupleType: () => checker.isTupleType(t),
    isTemplateLiteralType: () => !!(t.flags & ts.TypeFlags.TemplateLiteral),
    texts: (t as ts.TemplateLiteralType).texts,
    isStringLiteralType: () => t.isStringLiteral(),
    isNumberLiteralType: () => t.isNumberLiteral(),
    isBooleanLiteralType: () => !!(t.flags & ts.TypeFlags.BooleanLiteral),
  });
  type Type = { type: ts.Type };
  const of = (s: Symbol) => type(checker.getTypeOfSymbol(s.symbol));
  function at(node?: ts.Node) {
    const found = node && checker.getSymbolAtLocation(node);
    return found && symbol(found);
  }
  return {
    checker,
    getSymbolOfSourceFile: (file: string) => at(program.getSourceFile(file)),
    getExportsOfModule: (s: Symbol) => checker.getExportsOfModule(s.symbol).map(symbol),
    getAliasedSymbol: (s: Symbol) => symbol(checker.getAliasedSymbol(s.symbol)),
    getTypeOfSymbol: (s: Symbol | Symbol[]) => Array.isArray(s) ? s.map(of) : of(s),
    getDeclaredTypeOfSymbol: (s: Symbol) => type(checker.getDeclaredTypeOfSymbol(s.symbol)),
    getSymbolAtLocation: at,
    getTypeAtLocation: (node: ts.Node) => type(checker.getTypeAtLocation(node)),
    getTypeFromTypeNode: (node: ts.TypeNode) => type(checker.getTypeFromTypeNode(node)),
    getTypeArguments: (t: Type) => checker.getTypeArguments(t.type as ts.TypeReference).map(type),
    getDefaultFromTypeParameter: (t: Type) => { const value = t.type.getDefault(); return value && type(value); },
    getConstraintOfTypeParameter: (t: Type) => { const value = t.type.getConstraint(); return value && type(value); },
    isArrayType: (t: Type) => checker.isArrayType(t.type),
    getAwaitedType: (t: Type) => { const result = checker.getAwaitedType(t.type); return result && type(result); },
    isTypeAssignableTo: (a: Type, b: Type) => checker.isTypeAssignableTo(a.type, b.type),
    typeToString: (t: Type) => checker.typeToString(t.type),
  };
}
type Adapter = { checker: ts.TypeChecker };
