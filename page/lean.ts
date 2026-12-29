import type { AnyNode, AssignmentProperty, Expression, ObjectExpression, Pattern, Property } from "acorn";

type Field = AssignmentProperty | ObjectExpression["properties"][number];
const key = (field: Field) => field.type === "Property" && !field.computed ?
  field.key.type === "Identifier" ? field.key.name : field.key.type === "Literal" ? String(field.key.value) : undefined : undefined;
const callable = (value?: Expression) => value?.type === "FunctionExpression" || value?.type === "ArrowFunctionExpression";

function walk(node: AnyNode, enter: (node: AnyNode) => boolean | void) {
  if (enter(node) === false) return;
  for (const child of Object.values(node)) {
    if (Array.isArray(child)) {
      for (const item of child) if (item?.type) walk(item, enter);
    } else if (child?.type) walk(child, enter);
  }
}

function names(pattern?: Pattern) {
  if (!pattern) return [];
  if (pattern.type !== "ObjectPattern") return;
  const keys = [];
  for (const field of pattern.properties) {
    const name = field.type === "Property" && key(field);
    if (!name) return;
    keys.push(name);
  }
  return keys;
}

const card = new Set(["description", "tags", "icon", "accent", "display"]);
export function lean(source: string, parse: typeof import("acorn").parse, outputs?: ReadonlySet<string>) {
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
  function definition(object: ObjectExpression) {
    const fields = new Map(object.properties.flatMap(field => field.type === "Property" ? [[key(field), field.value] as const] : []));
    omit(object, (_, name) => card.has(name));
    const run = fields.get("execute"), show = fields.get("display");
    if (!outputs || !callable(run) || !callable(show) || /\barguments\b/.test(source.slice(run.start, run.end))) return;
    const read = names(run.params[1]), shown = names(show.params[1]);
    if (!read || !shown || !shown.length || run.params.some(param => param.type === "RestElement")) return;
    const previews = shown.filter(name => !read.includes(name) && !outputs.has(name) && name !== "error");
    if (!previews.length) return;
    function result(value: Expression) {
      if (value.type !== "ObjectExpression") return;
      omit(value, ({ value }, name) => previews.includes(name) && (callable(value) || value.type === "LogicalExpression" && value.operator === "&&" && callable(value.right)));
    }
    if (run.body.type !== "BlockStatement") return result(run.body);
    walk(run.body, item => {
      if (item.type === "FunctionDeclaration" || item.type === "FunctionExpression" || item.type === "ArrowFunctionExpression") return false;
      if (item.type === "ReturnStatement" && item.argument) result(item.argument);
    });
  }
  let receiver = false;
  walk(tree, item => {
    if (item.type === "ThisExpression") receiver = true;
    if (item.type === "CallExpression" && item.callee.type === "Identifier" && item.callee.name === "node" &&
      item.arguments[0]?.type === "ObjectExpression") definition(item.arguments[0]);
  });
  if (receiver) return source;
  let text = "", at = 0;
  for (const [start, end] of cuts.sort(([a], [b]) => a - b)) if (start >= at) {
    text += source.slice(at, start);
    at = end;
  }
  return text + source.slice(at);
}
