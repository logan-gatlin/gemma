import { folded } from "./sheet.js";

const { width = 1920, height = 1080 } = globalThis.screen ?? {};
const MONITORS = [{ id: "this-screen", name: "This screen", place: [0, 0, width, height], width, height }];

const GIVEN = `import { any, setting } from "@gemma/core";
export default {
  name: "Given",
  settings: { value: setting(any(), null), shape: setting(any(), any()) },
  outputs: ({ shape }) => ({ value: shape }),
  execute: ({ value }) => ({ value }),
};
`;

export const groupOf = (groups = {}, name) => groups[Object.keys(groups).find(key => name.startsWith(key) && /^\d+$/.test(name.slice(key.length)))];

const deep = shape => shape?.items ? 1 + deep(shape.items) : 0;
const levels = value => Array.isArray(value) ? 1 + Math.max(0, ...value.map(levels)) : 0;
const leaf = value => Array.isArray(value) ? leaf(value.find(item => item !== null)) : value;
const known = ["number", "string", "boolean"], open = { type: "any" }, isOpen = ({ type }) => type === "any" || type === "one";
const wholeOf = (value, shape) => shape.items ? deep(shape) === levels(value) && (shape.length === undefined || shape.length === value.length) && typeof leaf(value) === shape.items.type : typeof value === shape.type;
const fits = (value, port) => port.union ? port.union.some(shape => wholeOf(value, shape)) : JSON.stringify(shaped(value, port)) === JSON.stringify(port);
export function shaped(value, port) {
  if (isOpen(port)) return open;
  if (value === null || value === undefined) return port;
  if (port.union) return shaped(value, port.union.find(shape => wholeOf(value, shape)) ?? port.union[0]);
  const first = leaf(value), kind = typeof first, plain = known.includes(kind) ? { type: kind } : open;
  if (deep(port) > levels(value)) return plain;
  let shape = known.includes(port.type) && plain !== open && kind !== port.type ? plain : port;
  if (port.items && known.includes(port.items.type) && first !== undefined && kind !== port.items.type) shape = { type: "array", items: plain };
  for (let i = deep(shape); i < levels(value); i++) shape = { type: "array", items: shape };
  return shape;
}

export class Desk {
  constructor(call, { nodes, cables = [], files = {}, groups = [], panel, across }) {
    Object.assign(this, { call, nodes: nodes.map(node => ({ config: {}, given: {}, ...node })), cables, files, groups, panel, across, time: 0, sizes: {}, strange: [] });
    this.clear();
  }

  clear() {
    Object.assign(this, { displays: {}, layouts: {}, notes: {}, parts: {}, prints: {}, errors: {}, whole: true, played: 0 });
  }

  get ids() { return this.nodes.map(({ id }) => id); }
  get titles() { return Object.fromEntries(this.nodes.map(({ id, kind, title }) => [id, title ?? this.facts?.[kind]?.name ?? id])); }
  node(id) { return this.nodes.find(node => node.id === id); }

  note(id) {
    const { gave, ...note } = this.notes[this.node(id).kind] ?? {}, { outputs = {} } = this.interfaces?.[id] ?? {}, all = Object.entries(gave ?? {});
    return { ...note, gave: gave && Object.fromEntries(all.filter(([name]) => name in outputs)), kept: all.filter(([name]) => !(name in outputs)).map(([name, value]) => `${name}: ${value}`).join(", ") };
  }

  graph() {
    const nodes = [...this.nodes], cables = [...this.cables], groups = this.groups.map(group => ({ ...group, members: [...group.members] }));
    for (const { id, given } of this.nodes) for (const [port, value] of Object.entries(given)) {
      const from = id + ">" + port, spec = this.interfaces?.[id];
      nodes.push({ id: from, kind: "given", config: { value, shape: shaped(value, spec?.inputs?.[port] ?? groupOf(spec?.groups, port)?.shape ?? open) } });
      cables.push({ from: { node: from, port: "value" }, to: { node: id, port } });
      groups.find(({ members }) => members.includes(id))?.members.push(from);
    }
    return folded({ nodes, cables, groups });
  }

  async open() {
    const kinds = [...new Set([...this.nodes.map(({ kind }) => kind), "given"])];
    const { stage, faults, facts, ...ports } = await this.call("open", kinds, { ...this.files, "given.js": GIVEN }, this.graph());
    this.clear();
    Object.assign(this, { stage, faults, facts });
    if (Object.keys(faults).length) return false;
    this.taken(ports);
    if (this.panel) await this.mount(this.panel, this.across);
    await this.arrange({}, {});
    const left = this.nodes.flatMap(({ id, values = {} }) => Object.entries(values).map(([name, value]) => ({ id, name, value })));
    for (const node of this.nodes) delete node.values;
    for (let more = true; more && left.length;) {
      more = false;
      for (const { id, name, value } of left.splice(0)) {
        const { config, given } = this.node(id), { config: own, inputs, groups = {} } = this.interfaces[id];
        if (name in own && (!(name in inputs) || value !== null && fits(value, inputs[name]))) config[name] = value;
        else if (name in inputs || groupOf(groups, name)) given[name] = value;
        else {
          left.push({ id, name, value });
          continue;
        }
        more = true;
      }
      if (more) await this.update();
    }
    this.strange = left.map(({ id, name }) => ({ id, name }));
    return true;
  }

  taken({ interfaces, wrong, signs }) {
    Object.assign(this, { interfaces, wrong, signs });
  }

  sign(id) {
    const sign = this.signs[id];
    if (!sign) return undefined;
    const named = Object.keys(this.facts).find(kind => kind.split("#").pop() === sign.icon);
    return { ...sign, icon: this.facts[sign.icon ? named : sign.kind]?.icon };
  }

  async update(whole = true) {
    this.taken(await this.call("graph", this.stage, this.graph()));
    if (whole) this.whole = true;
  }

  async mount(panel, across) {
    await this.call("panel", this.stage, panel, across ?? null);
    Object.assign(this, { panel, across, whole: true });
  }

  async arrange(open, sizes) {
    await this.call("windows", this.stage, { monitors: MONITORS, open }, sizes);
    this.windows = {};
  }

  async close() {
    if (this.stage !== undefined) await this.call("close", this.stage);
    this.stage = undefined;
  }

  async play(limit = 8) {
    const whole = this.whole || this.played++ % 600 === 599, { went, displays, layouts, notes, outside, parts, prints, errors, animate, transitioning, panelView, windows } = await this.call("play", this.stage, this.time, this.ids, this.titles, { limit, whole, sizes: this.sizes });
    if (whole) Object.assign(this, { displays: {}, parts: {}, prints: {}, whole: false });
    Object.assign(this.displays, displays);
    Object.assign(this.layouts, layouts);
    for (const { id } of this.nodes) if (this.layouts[id]?.error) errors[id] ??= this.layouts[id].error;
    if (panelView) this.panelView = panelView;
    Object.assign(this.windows, windows);
    this.laid ||= Object.keys(layouts).length > 0;
    Object.assign(this.notes, notes);
    Object.assign(this.parts, parts);
    Object.assign(this.prints, prints);
    Object.assign(this, { errors, went, outside, moving: animate || transitioning });
    return { displays, layouts, notes };
  }
}
