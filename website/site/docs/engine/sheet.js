const LATE = "~", INSIDE = "in", WIDE = 100;

export function opened({ nodes: all = {} }) {
  const nodes = [], cables = [], groups = [], positions = {};
  const plugged = (node, ports, home) => {
    for (const [port, cable] of Object.entries(ports)) if (cable) {
      const late = cable.startsWith(LATE), name = cable.slice(+late), at = name.indexOf("."), from = name.slice(0, at);
      cables.push({ from: { node: from === INSIDE ? `${home}/${INSIDE}` : from, port: name.slice(at + 1) }, to: { node, port }, ...late && { late } });
    }
  };
  const level = (items, home, above) => {
    for (const [id, { kind, name = id, at, inputs = {}, outputs = {}, settings = {}, nodes: inner }] of Object.entries(items)) {
      const path = [...above, id];
      if (at && !home) positions[id] = at;
      plugged(id, inputs, home);
      if (!inner) {
        nodes.push({ id, kind, config: settings, path });
        continue;
      }
      plugged(id + "/out", outputs, id);
      groups.push({ id, name, members: Object.keys(inner), inputs: Object.keys(inputs), outputs: Object.keys(outputs), path });
      level(inner, id, [...path, "nodes"]);
    }
  };
  level(all, undefined, ["nodes"]);
  return { nodes, cables, groups, positions };
}

export const named = ({ from, late }) => `${late ? LATE : ""}${from.node.split("/").pop()}.${from.port}`;

export function folded({ nodes, cables, groups = [] }) {
  const homes = new Map(groups.flatMap(({ id, members }) => members.map(member => [member, id]))), blank = ports => Object.fromEntries(ports.map(port => [port, null]));
  const items = new Map([
    ...groups.map(({ id, name, inputs, outputs }) => [id, { name, inputs: blank(inputs), outputs: blank(outputs), nodes: {} }]),
    ...nodes.map(({ id, kind, at, config = {} }) => [id, { kind, at, inputs: {}, settings: config }]),
  ]);
  for (const cable of cables) {
    const [id, inner] = cable.to.node.split("/");
    items.get(id)[inner ? "outputs" : "inputs"][cable.to.port] = named(cable);
  }
  const told = value => value !== undefined && (Object(value) !== value || Object.keys(value).length > 0);
  const level = home => Object.fromEntries([...items].filter(([id]) => homes.get(id) === home).map(([id, item]) => [id, Object.fromEntries(Object.entries(item.nodes ? { ...item, nodes: level(id) } : item).filter(([, value]) => told(value)))]));
  return { nodes: level() };
}

export function written(whole) {
  const flat = value => {
    if (Object(value) !== value) return JSON.stringify(value);
    if (Array.isArray(value)) return `[${value.map(flat).join(", ")}]`;
    const parts = Object.entries(value).map(([key, value]) => `${JSON.stringify(key)}: ${flat(value)}`);
    return parts.length ? `{ ${parts.join(", ")} }` : "{}";
  };
  const lay = (value, before, deep) => {
    const line = flat(value), list = Array.isArray(value), gap = "\n" + "  ".repeat(deep);
    if (Object(value) !== value || !Object.keys(value).length || before + line.length <= WIDE) return line;
    const parts = Object.entries(value).map(([key, value]) => {
      const lead = list ? "" : JSON.stringify(key) + ": ";
      return `${gap}  ${lead}${lay(value, 2 * deep + 2 + lead.length, deep + 1)}`;
    });
    return `${list ? "[" : "{"}${parts.join(",")}${gap}${list ? "]" : "}"}`;
  };
  return lay(whole, 0, 0) + "\n";
}
