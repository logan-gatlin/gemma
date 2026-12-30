import type { ObjectExpression, Property } from "acorn";

type Field = ObjectExpression["properties"][number];
const key = (field: Field) => field.type === "Property" && !field.computed ?
  field.key.type === "Identifier" ? field.key.name : field.key.type === "Literal" ? String(field.key.value) : undefined : undefined;
const card = new Set(["description", "tags", "icon", "accent", "display"]);
export function lean(source: string, parse: typeof import("acorn").parse) {
  let tree;
  try { tree = parse(source, { ecmaVersion: "latest", sourceType: "module" }); }
  catch { return source; }
  const cuts: [number, number][] = [];
  function omit(object: ObjectExpression, skip: (field: Property, name: string) => boolean) {
    const { properties } = object;
    for (const [i, field] of properties.entries()) {
      const name = key(field);
      if (name && field.type === "Property" && field.kind === "init" && skip(field, name))
        cuts.push([field.start, properties[i + 1]?.start ?? object.end - 1]);
    }
  }
  for (const item of tree.body) {
    if (item.type !== "ExportDefaultDeclaration" || item.declaration.type !== "ClassDeclaration") continue;
    for (const field of item.declaration.body.body) {
      if (field.type === "StaticBlock" || field.computed || field.key.type !== "Identifier") continue;
      if (!field.static && field.key.name === "display") cuts.push([field.start, field.end]);
      if (field.static && field.key.name === "meta" && field.type === "PropertyDefinition" && field.value?.type === "ObjectExpression")
        omit(field.value, (_, name) => card.has(name));
    }
  }
  let text = "", at = 0;
  for (const [start, end] of cuts.sort(([a], [b]) => a - b)) if (start >= at) {
    text += source.slice(at, start);
    at = end;
  }
  return text + source.slice(at);
}
