import type { Call, Example, Files, Frame, Mode, Node, Note, Outside, Ports, Went, Windows } from "./api.js";
import type { CardInfo, Group, Layout, Wire } from "./view.js";
import type { Picture, Size } from "../monitor.js";

const { width = 1920, height = 1080 } = globalThis.screen ?? {};
const MONITORS = [{ id: "this-screen", name: "This screen", place: [0, 0, width, height], width, height }];

export class Desk {
  declare call: Call;
  declare source?: string;
  declare nodes: Node[];
  declare cables: Wire[];
  declare files: Files;
  declare lines: Example["lines"];
  declare signatures: Example["signatures"];
  declare faults: Files;
  declare groups: Group[];
  declare time: number;
  declare played: number;
  declare stage?: number;
  declare whole: boolean;
  declare laid?: boolean;
  declare moving: boolean;
  declare facts: Record<string, CardInfo>;
  declare interfaces: Ports["interfaces"];
  declare wrong: Ports["wrong"];
  declare signs: Ports["signs"];
  declare displays: Frame["displays"];
  declare parts: Frame["parts"];
  declare prints: Record<string, Uint8Array>;
  declare errors: Frame["errors"];
  declare layouts: Record<string, Layout>;
  declare notes: Record<string, Note>;
  declare windows: Record<string, Picture | null>;
  declare went: Partial<Went>;
  declare late: boolean;
  declare outside: Outside;
  declare touched?: Record<string, readonly unknown[]>;

  constructor(call: Call, { source, nodes, cables = [], files = {}, signatures, lines, groups = [] }: Example) {
    Object.assign(this, { call, source, nodes: nodes.map(node => ({ args: {}, config: {}, given: {}, ...node })), cables, files, signatures, lines, groups, time: 0 });
    this.clear();
  }

  clear() {
    Object.assign(this, { displays: {}, layouts: {}, notes: {}, parts: {}, prints: {}, errors: {}, whole: true, played: 0 });
  }

  get ids() { return this.nodes.map(({ id }) => id); }
  get surface() {
    const parents = new Map<string, string>();
    for (const [host, layout] of Object.entries(this.layouts)) for (const { id } of layout.mounts ?? []) parents.set(id, host);
    if (!parents.size) return { ids: this.ids, groups: this.groups, cables: this.cables };
    const owner = (id: string): string => parents.has(id) ? owner(parents.get(id)!) : id;
    const visible = (id: string): boolean => !parents.has(id) && !this.groups.some(group => group.members.includes(id) && !visible(group.id));
    const cables = this.cables.map(({ from, to }) => ({ from: { ...from, node: owner(from.node) }, to: { ...to, node: owner(to.node) } }));
    return { ids: this.ids.filter(visible), groups: this.groups.filter(group => visible(group.id)), cables };
  }
  get titles() { return Object.fromEntries(this.nodes.map(({ id, kind, title }) => [id, title ?? this.facts?.[kind]?.name ?? id])); }
  node(id: string) { return this.nodes.find(node => node.id === id)!; }

  original(kind: string, line: number) { return this.lines?.[kind]?.[line - 1] ?? line; }

  note(id: string) {
    const { gave, ...note } = this.notes[this.node(id).kind] ?? {}, { outputs = {} } = this.interfaces?.[id] ?? {}, all = Object.entries(gave ?? {});
    return { ...note, gave: gave && Object.fromEntries(all.filter(([name]) => name in outputs)), kept: all.filter(([name]) => !(name in outputs)).map(([name, value]) => `${name}: ${value}`).join(", ") };
  }

  edits() {
    return { source: this.source, nodes: this.nodes.map(({ id, kind, args, config }) => ({ id, kind, args, config })), cables: [...this.cables] };
  }

  graph() {
    const graph = this.edits(), { nodes, cables } = graph;
    for (const { id, given } of this.nodes) for (const [port, value] of Object.entries(given)) {
      const from = id + ">" + port;
      nodes.push({ id: from, kind: "given", args: {}, config: { value } });
      cables.push({ from: { node: from, port: "value" }, to: { node: id, port } });
    }
    return graph;
  }

  async open() {
    const kinds = [...new Set([...this.nodes.map(({ kind }) => kind), "given"])];
    const { stage, faults, facts, ...ports } = await this.call("open", kinds, this.files, this.graph(), this.signatures);
    this.clear();
    Object.assign(this, { stage, faults, facts });
    if (Object.keys(faults).length || !ports.interfaces || !ports.wrong || !ports.signs) return false;
    this.taken({ interfaces: ports.interfaces, wrong: ports.wrong, signs: ports.signs });
    await this.arrange({}, {});
    return true;
  }

  taken({ interfaces, wrong, signs }: Ports) {
    for (const [id, spec] of Object.entries(interfaces)) for (const [field, slot] of Object.entries(spec.slots ?? {})) {
      const fault = Object.values(slot.errors)[0];
      if (fault) (wrong[id] ??= {})[field] = fault;
    }
    Object.assign(this, { interfaces, wrong, signs });
  }

  sign(id: string) {
    const sign = this.signs[id];
    if (!sign) return undefined;
    const named = Object.keys(this.facts).find(kind => kind.split("#").pop() === sign.icon);
    return { ...sign, icon: this.facts[(sign.icon ? named : sign.kind) ?? ""]?.icon };
  }

  async update(whole = true) {
    this.taken(await this.call("graph", this.stage!, this.graph()));
    if (whole) this.whole = true;
  }

  async arrange(open: Windows["open"], sizes: Record<string, Size>) {
    await this.call("windows", this.stage!, { monitors: MONITORS, open }, sizes);
    this.windows = {};
  }

  async close() {
    if (this.stage !== undefined) await this.call("close", this.stage);
    this.stage = undefined;
  }

  async play(limit = 8, mode: Mode = "advance", held: string[] = []) {
    const whole = this.whole || this.played++ % 600 === 599, { late, went, displays, layouts, notes, outside, parts, prints, errors, animate, transitioning, windows } = await this.call("play", this.stage!, this.time, this.ids, this.titles, { limit, mode, whole, held });
    if (whole) Object.assign(this, { displays: {}, parts: {}, prints: {}, whole: false });
    Object.assign(this.displays, displays);
    Object.assign(this.layouts, layouts);
    for (const { id } of this.nodes) if (this.layouts[id]?.error) errors[id] ??= this.layouts[id].error;
    Object.assign(this.windows, windows);
    this.laid ||= Object.keys(layouts).length > 0;
    for (const [kind, note] of Object.entries(notes)) {
      if (!this.lines?.[kind]) continue;
      const original = (line: number) => this.original(kind, line);
      if (note.fell) note.fell = note.fell.map(original);
      for (const marks of [note.reads, note.parts ?? {}])
        for (const key of Object.keys(marks)) marks[key] = marks[key].map(original);
    }
    Object.assign(this.notes, notes);
    for (const [mine, news] of [[this.parts, parts], [this.prints, prints]] as const) for (const [id, part] of Object.entries(news)) {
      if (part === null) delete mine[id];
      else mine[id] = part;
    }
    Object.assign(this, { errors, late, went, outside, moving: animate || transitioning });
    return { displays, layouts, notes };
  }
}
