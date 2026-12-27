import type { Call, Example, Files, Frame, Mode, Node, Note, Outside, Ports, Went, Windows } from "./api.js";
import type { CardInfo, Group, Layout, PanelView, Wire } from "./view.js";
import type { Picture, Size } from "../monitor.js";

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

export class Desk {
  declare call: Call;
  declare source?: string;
  declare nodes: Node[];
  declare cables: Wire[];
  declare files: Files;
  declare faults: Files;
  declare groups: Group[];
  declare panel: unknown;
  declare across?: number;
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
  declare prints: Frame["prints"];
  declare errors: Frame["errors"];
  declare layouts: Record<string, Layout>;
  declare notes: Record<string, Note>;
  declare windows: Record<string, Picture | null>;
  declare panelView?: PanelView;
  declare went: Partial<Went>;
  declare outside: Outside;
  declare touched?: Record<string, readonly unknown[]>;

  constructor(call: Call, { source, nodes, cables = [], files = {}, groups = [], panel, across }: Example) {
    Object.assign(this, { call, source, nodes: nodes.map(node => ({ config: {}, given: {}, ...node })), cables, files, groups, panel, across, time: 0 });
    this.clear();
  }

  clear() {
    Object.assign(this, { displays: {}, layouts: {}, notes: {}, parts: {}, prints: {}, errors: {}, whole: true, played: 0 });
  }

  get ids() { return this.nodes.map(({ id }) => id); }
  get titles() { return Object.fromEntries(this.nodes.map(({ id, kind, title }) => [id, title ?? this.facts?.[kind]?.name ?? id])); }
  node(id: string) { return this.nodes.find(node => node.id === id)!; }

  note(id: string) {
    const { gave, ...note } = this.notes[this.node(id).kind] ?? {}, { outputs = {} } = this.interfaces?.[id] ?? {}, all = Object.entries(gave ?? {});
    return { ...note, gave: gave && Object.fromEntries(all.filter(([name]) => name in outputs)), kept: all.filter(([name]) => !(name in outputs)).map(([name, value]) => `${name}: ${value}`).join(", ") };
  }

  edits() {
    return { source: this.source, nodes: this.nodes.map(({ id, kind, config }) => ({ id, kind, config })), cables: [...this.cables] };
  }

  graph() {
    const graph = this.edits(), { nodes, cables } = graph;
    for (const { id, given } of this.nodes) for (const [port, value] of Object.entries(given)) {
      const from = id + ">" + port, input = this.interfaces?.[id].inputs[port];
      nodes.push({ id: from, kind: "given", config: { value, shape: input && input.type !== "one" ? input : { type: "any" } } });
      cables.push({ from: { node: from, port: "value" }, to: { node: id, port } });
    }
    return graph;
  }

  async open() {
    const kinds = [...new Set([...this.nodes.map(({ kind }) => kind), "given"])];
    const { stage, faults, facts, ...ports } = await this.call("open", kinds, { ...this.files, "given.js": GIVEN }, this.graph());
    this.clear();
    Object.assign(this, { stage, faults, facts });
    if (Object.keys(faults).length || !ports.interfaces || !ports.wrong || !ports.signs) return false;
    this.taken({ interfaces: ports.interfaces, wrong: ports.wrong, signs: ports.signs });
    if (this.nodes.some(node => Object.keys(node.given).length)) await this.update();
    if (this.panel) await this.mount(this.panel, this.across);
    await this.arrange({}, {});
    return true;
  }

  taken({ interfaces, wrong, signs }: Ports) {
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

  async mount(panel: unknown, across?: number) {
    await this.call("panel", this.stage!, panel, across ?? null);
    Object.assign(this, { panel, across, whole: true });
  }

  async arrange(open: Windows["open"], sizes: Record<string, Size>) {
    await this.call("windows", this.stage!, { monitors: MONITORS, open }, sizes);
    this.windows = {};
  }

  async close() {
    if (this.stage !== undefined) await this.call("close", this.stage);
    this.stage = undefined;
  }

  async play(limit = 8, mode: Mode = "advance") {
    const whole = this.whole || this.played++ % 600 === 599, { went, displays, layouts, notes, outside, parts, prints, errors, animate, transitioning, panelView, windows } = await this.call("play", this.stage!, this.time, this.ids, this.titles, { limit, mode, whole });
    if (whole) Object.assign(this, { displays: {}, parts: {}, prints: {}, whole: false });
    Object.assign(this.displays, displays);
    Object.assign(this.layouts, layouts);
    for (const { id } of this.nodes) if (this.layouts[id]?.error) errors[id] ??= this.layouts[id].error;
    if (panelView) this.panelView = panelView;
    Object.assign(this.windows, windows);
    this.laid ||= Object.keys(layouts).length > 0;
    Object.assign(this.notes, notes);
    for (const [id, part] of Object.entries(parts)) {
      if (part === null) delete this.parts[id];
      else this.parts[id] = part;
    }
    Object.assign(this.prints, prints);
    Object.assign(this, { errors, went, outside, moving: animate || transitioning });
    return { displays, layouts, notes };
  }
}
