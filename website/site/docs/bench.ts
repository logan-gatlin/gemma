import type { Example, Files, Gesture, Outside } from "./engine/api.js";
import type { Action, Angles, Canvas, Control, Jack, Wire } from "./engine/view.js";
import type { Layouts, nested } from "./floor.js";
import type { Content, Tag } from "./card.js";
import { follow, unpack } from "../../../page/facts.js";
import { Cable } from "./cables.js";
import { boundTo, el, make, painter, patch } from "./card.js";
import { Checker } from "./check.js";
import { Desk } from "./engine/desk.js";
import { compiled, cut } from "./engine/script.js";
import { hands } from "./hands.js";
import { call, whenLost } from "./live.js";
import { Monitor } from "./monitor.js";
import { Pane, saved, still, thumb, tool } from "./pane.js";

export interface Sample extends Example {
  id: string; title: string; path: string; time: number; cables: Wire[]; files: Files; shelf?: Files;
  slot?: string; language?: string; own?: boolean; fresh?: number[]; laid?: { far: Layouts; close: ReturnType<typeof nested> };
}
export interface Place { line?: number | string; file?: string }
export interface Fault extends Place { message: string; refused?: boolean }
export const faultOf = (error: unknown): Fault => error instanceof Error ? error : new Error(String(error));

const pen = document.createElement("canvas").getContext("2d")!, wide = new Map<string, number>();
export function measure(text: string, size: number, bold?: boolean) {
  const key = `${bold ? 700 : 400} ${size}px 'Adwaita Sans'|${text}`;
  if (!wide.has(key)) {
    if (wide.size > 4000) wide.clear();
    pen.font = key.slice(0, key.indexOf("|"));
    wide.set(key, pen.measureText(text).width);
  }
  return wide.get(key)!;
}

const running = new Set<Bench>(), { facts, listen, news } = follow(running, bench => bench.bed, bed => bed.matches(":hover, :focus-within"));
let last = 0, frame = 0;
document.addEventListener("visibilitychange", () => { last = performance.now(); });
function turn(now: number) {
  const spent = document.hidden ? 0 : Math.max(0, now - last) / 1000;
  last = now;
  for (const bench of running) bench.pass(spent);
  frame = running.size ? requestAnimationFrame(turn) : 0;
}
function run(bench: Bench) {
  running.add(bench);
  if (!frame) {
    last = performance.now();
    frame = requestAnimationFrame(turn);
  }
}

export let cap: Canvas | undefined;

const sign = (d: string) => `<svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true">${d}</svg>`;
const signs = {
  play: sign(`<path d="M4.5 2.6v10.8L13 8z"/>`), pause: sign(`<path d="M3.8 3h3v10h-3zM9.2 3h3v10h-3z"/>`),
  more: sign(`<path d="M6.8 3h2.4v3.8H13v2.4H9.2V13H6.8V9.2H3V6.8h3.8z"/>`), less: sign(`<path d="M3 6.8h10v2.4H3z"/>`), all: sign(`<path d="M2 2h5v2.2H4.2V7H2zM9 11.8h2.8V9H14v5H9z"/>`),
  step: sign(`<path d="M3 3v10l6.6-5zM10.6 3h2.4v10h-2.4z"/>`), start: sign(`<path d="M13 3v10L6.4 8zM3 3h2.4v10H3z"/>`),
};
export const key = (name: keyof typeof signs, label: string, act: (event: MouseEvent) => void) => {
  const button = document.createElement("button");
  Object.assign(button, { type: "button", className: "key", title: label, innerHTML: signs[name] });
  button.setAttribute("aria-label", label);
  button.addEventListener("click", act);
  return button;
};

export function where(source: string) {
  return new Promise<number | undefined>(done => {
    const script = document.createElement("script"), blob = URL.createObjectURL(new Blob([`(function () { async function $() { ${compiled(source).code}\n} });`], { type: "text/javascript" }));
    const over = (line?: number) => {
      window.removeEventListener("error", told, true);
      URL.revokeObjectURL(blob);
      script.remove();
      done(line);
    };
    const told = (event: ErrorEvent) => {
      if (event.filename !== blob) return;
      event.preventDefault();
      over(event.lineno);
    };
    window.addEventListener("error", told, true);
    script.onload = script.onerror = () => setTimeout(over);
    script.src = blob;
    document.head.append(script);
  });
}

const benches = new Set<Bench>();
whenLost(() => { for (const bench of benches) bench.lost(); });

export const plain = (said: unknown) => String(said).split(/\n\s+at /)[0].replace(/^(Syntax|Type|Reference|Range)?Error: /, "").replace(/\s+at \S+ \(.*$/s, "");
const bare = (said: string) => said.replace(/^"(.*)"$/s, "$1");
function coreOf(said: string) {
  if (/^"?[\w$]+"?$/.test(said)) return bare(said);
  return /"([\w$]+)"/.exec(said)?.[1] ?? /^(?:inputs|config|outputs|previous)\.([\w$]+)$/.exec(said)?.[1];
}

const LACKS = /^(This page has no|A web page can.t) /;
const lacking = (desk: Desk) => [...Object.values(desk.errors), ...Object.values(desk.displays).map(({ error }) => error)].find(error => LACKS.test(error ?? ""));

export class Bench {
  declare root: HTMLElement;
  declare bed: HTMLElement;
  declare fit: HTMLElement;
  declare tape: HTMLElement;
  declare told: HTMLElement;
  declare pause: HTMLButtonElement;
  declare tick: HTMLOutputElement;
  declare fault: HTMLButtonElement & { $go?: () => void };
  declare scale: number;
  declare clock: number;
  declare steps: number;
  declare most?: number;
  declare typing?: number;
  declare playing: boolean;
  declare stepping: boolean;
  declare dead: boolean;
  declare visible: boolean;
  declare busy: boolean;
  declare dirty: boolean;
  declare print?: string;
  declare counting?: string;
  declare shownNote?: string;
  declare wrong?: string;
  declare pinned?: string;
  declare hovered?: string;
  declare stale?: string | false;
  declare turn?: object;
  declare checker?: Checker;
  declare pane: Pane;
  declare panes?: Map<string, Pane>;
  declare example: Sample;
  declare showing?: Sample;
  declare desk?: Desk;
  declare window?: Monitor;
  declare lines: Record<number, string>;
  declare edits: Map<string, string>;
  declare cards: Map<string, { dom?: Element; tree?: Tag; shape?: string }>;
  declare leads: Map<string, Cable>;
  declare ties?: SVGSVGElement;
  declare toldTree?: Tag;
  declare touchedNames?: Set<string>;
  declare wires?: Record<string, Angles>;
  declare halos?: HTMLElement[];
  declare grips: string[];
  declare wokeUp?: () => void;
  declare painted?: () => void;
  declare sorry?: HTMLElement;
  spots?(id: string): HTMLElement | undefined;
  get far() { return false; }

  constructor(root: HTMLElement) {
    Object.assign(this, { root, scale: 1, clock: 0, playing: !still.matches, edits: new Map(), cards: new Map(), leads: new Map(), lines: {}, grips: [] });
    this.stand();
    hands(this, this.fit);
    this.linked();
    new ResizeObserver(() => { this.fitted(); this.tell(); }).observe(this.bed);
    benches.add(this);
  }

  stand() {
    const { root } = this, add = (name: string, inside = root) => inside.appendChild(Object.assign(document.createElement("div"), { className: name }));
    this.bed = root.querySelector(".bed") ?? add("bed");
    this.fit = this.bed.querySelector(".fit") ?? add("fit", this.bed);
    const glass = root.querySelector<HTMLElement>(".glass") ?? Object.assign(add("glass"), { innerHTML: `<div class="tabs"><b></b></div><pre class="code"><code></code></pre>` });
    this.tape = document.createElement("div");
    this.tape.className = "tape";
    glass.before(this.tape);
    root.querySelector("p.fault")?.remove();
    this.print = this.fit.innerHTML;
    this.told = document.createElement("div");
    this.told.className = "told";
    this.bed.before(this.keyed());
    this.tape.append(this.told, this.faulty());
    this.pane = new Pane(glass, source => this.typed(source), () => this.typed(this.example.source ?? ""));
    tool(this.pane.tabs, "Download", () => saved(this.example.slot ? this.example.path.split("/").at(-1) + ".wgsl" : this.example.title.split("/").at(-1)!.replace(/ /g, "-") + (this.example.own ? "" : ".js"), new Blob([this.code], { type: "text/javascript" })));
  }
  taking(take: () => void) {
    const button = Object.assign(document.createElement("button"), { type: "button", className: "take", textContent: "Download project" });
    button.addEventListener("click", take);
    return button;
  }
  keyed() {
    const keys = document.createElement("div");
    keys.className = "keys";
    this.pause = key("pause", "Pause", () => this.hold(this.playing));
    keys.append(key("start", "To the start", () => this.rewind()), this.pause, key("step", "One step", () => this.single()));
    this.tick = keys.appendChild(document.createElement("output"));
    return keys;
  }
  faulty() {
    this.fault = document.createElement("button");
    Object.assign(this.fault, { className: "fault", hidden: true, type: "button" });
    this.fault.setAttribute("aria-live", "polite");
    this.fault.addEventListener("click", () => this.fault.$go?.());
    return this.fault;
  }

  get code() { return this.edits.get(this.example.id) ?? this.example.source ?? ""; }
  get id() { return this.desk?.ids[0]!; }
  group(port: string) {
    const { groups = {} } = this.desk?.interfaces[this.id] ?? {};
    return Object.keys(groups).find(name => name === port || groups[name].members.includes(port));
  }
  members(name: string) { return this.desk!.interfaces[this.id].groups?.[name]?.members ?? [name]; }

  async load(example: Sample, { fresh = true } = {}) {
    if (this.example === example && fresh) return;
    this.example = example;
    this.typing = undefined;
    this.written();
    if (fresh) this.pane.scroller.scrollTop = 0;
    if (example.fresh?.length) this.pane.seen(Math.min(...example.fresh), Math.max(...example.fresh), false);
    this.clock = example.time;
    await this.open(true);
  }

  async open(anew: boolean) {
    const mine = this.turn = {}, before = this.desk;
    let good = false, fault: Fault | undefined, desk: Desk | undefined;
    try {
      const project = this.given(!anew && before?.interfaces ? before : undefined);
      const edits = this.changedCode();
      if (edits) {
        const checked = await (this.checker ??= new Checker()).check(edits);
        if (this.turn !== mine) return;
        Object.assign(project, checked, { files: { ...project.files, ...checked.files } });
      }
      desk = new Desk(call, project);
      cap ??= await call("cap").catch(() => undefined);
      good = await desk.open();
      cap ??= await call("cap").catch(() => undefined);
      if (good) {
        desk.time = this.clock;
        await desk.play(1000, this.clock ? "advance" : "live");
        if (edits) for (const { id, kind } of desk.nodes) {
          const message = desk.errors[id] ?? desk.displays[id]?.error;
          if (!message || !desk.signatures?.[kind]) continue;
          fault = { message, line: desk.notes[kind]?.fell?.[0], file: this.fileOf(kind) };
          good = false;
          break;
        }
      } else fault = { message: Object.values(desk.faults)[0] };
    } catch (error) {
      [good, fault] = [false, faultOf(error)];
    }
    if (this.turn !== mine) return desk?.close().catch(() => {});
    if (fault?.refused) return this.refused();
    if (!good || !desk) {
      desk?.close().catch(() => {});
      if (anew && !this.panes && this.showing !== this.example) this.emptied();
      const place = await this.blamed(fault!, desk);
      if (this.turn === mine) this.broken(fault!.message, place);
      return;
    }
    this.desk = desk;
    this.clock = desk.went.time!;
    this.steps = 0;
    this.stepping = false;
    this.showing = this.example;
    this.root.classList.remove("empty");
    before?.close().catch(() => {});
    this.dead = false;
    this.clearLines();
    this.stale = false;
    this.wrong = this.shownNote = undefined;
    this.written();
    this.waking();
    this.paint();
    this.tell();
    if (this.desk && this.visible !== false) run(this);
  }

  clearLines() { this.lines = {}; }

  emptied() {
    this.desk?.close().catch(() => {});
    this.desk = this.showing = this.shownNote = this.toldTree = undefined;
    this.cards.clear();
    this.fit.replaceChildren();
    this.told.replaceChildren();
    this.root.classList.add("empty");
    running.delete(this);
  }

  refused() {
    const several = this.example.nodes.length > 1;
    this.resting(`This browser doesn't let the node${several ? "s" : ""} run, so this is a picture of ${several ? "them" : "it"}.`);
    for (const pane of this.panes?.values() ?? [this.pane]) pane.locked();
  }

  resting(why: string) {
    const { root, example } = this;
    if (this.print !== undefined) this.fit.innerHTML = root.matches(".table") ? document.getElementById(example.id)?.querySelector(".fit")?.innerHTML ?? "" : this.print;
    this.fitted();
    this.sorry ??= Object.assign(document.createElement("p"), { className: "sorry" });
    this.sorry.textContent = why;
    root.classList.add("still");
    this.bed.after(this.sorry);
  }
  waking() {
    this.sorry?.remove();
    this.root.classList.remove("still");
  }
  lacks() {
    const lack = !this.spots && this.desk && lacking(this.desk);
    if (!lack || !this.desk) return false;
    this.desk.close().catch(() => {});
    this.desk = undefined;
    running.delete(this);
    this.cards.clear();
    this.resting(plain(lack).replace(/\.$/, ", so this is a picture of the node."));
    return true;
  }

  fileOf(kind: string) { return kind + (this.example.language === "ts" ? ".ts" : ".js"); }

  changedCode(): Files | undefined {
    const { own, slot, nodes, id } = this.example;
    if (own && !slot && this.edits.has(id)) return { [this.fileOf(nodes[0].kind)]: this.code };
  }

  given(before?: Desk): Example {
    const { example } = this;
    return {
      nodes: example.nodes.map(node => {
        const old = before?.node(node.id);
        return { ...node, config: { ...node.config, ...old?.config, ...example.slot && { [example.slot]: this.code.trimEnd() } }, args: { ...node.args, ...old?.args }, given: { ...node.given, ...old?.given } };
      }),
      cables: example.cables, files: example.files, signatures: example.signatures, lines: example.lines,
    };
  }
  async blamed(fault: Fault, desk?: Desk): Promise<Place> {
    if (fault.line) return fault;
    const said = fault.message, rows = this.code.split("\n");
    if (/^SyntaxError|Unexpected|Invalid|missing/.test(said)) return { line: await where(this.code).catch(() => undefined) };
    const kind = (desk ?? this.example).nodes[0].kind;
    const told = said.split(this.fileOf(kind) + ":").slice(1).map(rest => desk?.original(kind, parseInt(rest)) ?? parseInt(rest)).find(line => line <= rows.length), key = /^(?:[\w$]+\.)*([\w$]+):/.exec(said)?.[1];
    return { line: told ?? (rows.findIndex(row => key && new RegExp(`(^|[\\s,{])${key.replace(/\$/g, "\\$&")}\\s*[:(,]`).test(row)) + 1 || undefined) };
  }

  lost() {
    this.desk = undefined;
    running.delete(this);
    this.dead = true;
  }

  shown(visible: boolean) {
    if (this.visible === visible) return;
    this.visible = visible;
    if (!visible) this.window || running.delete(this);
    else if (this.desk) run(this);
    else if (this.example && this.dead) this.open(true);
  }

  async pass(spent: number) {
    const { desk } = this, { tick, next, pending, running } = desk?.went ?? {};
    if (this.playing && tick != null && !this.stepping) this.clock += spent;
    if (!desk || this.busy) return;
    if (!this.steps && !pending && !this.dirty && !this.window && !desk.moving && !running && (next === null || next === undefined || next > this.clock)) return this.counted();
    this.busy = true;
    this.dirty = false;
    try {
      desk.time = this.clock;
      const controls = desk.outside?.controls;
      const step = !pending && this.steps > 0;
      if (step) {
        this.steps--;
        this.stepping = true;
      }
      await desk.play(1, step ? "step" : "live", this.grips);
      if (this.desk === desk && desk.outside.controls.some(name => !controls?.includes(name))) this.tell();
      if (this.desk === desk && !desk.went.pending && (this.stepping || !this.playing || tick == null)) {
        this.clock = desk.went.time!;
        this.stepping = false;
      }
      if (this.desk === desk) this.paint();
    } catch (error) {
      if (this.desk === desk) this.failed(error);
    }
    this.busy = false;
  }

  hold(on: boolean) {
    this.playing = !on;
    if (on && this.desk) this.clock = this.desk.went.time!;
    this.pause.innerHTML = signs[on ? "play" : "pause"];
    this.pause.title = on ? "Go on" : "Pause";
    this.pause.setAttribute("aria-label", this.pause.title);
  }
  single() {
    this.hold(true);
    this.steps++;
    this.dirty = true;
  }
  async rewind() {
    if (!this.desk) return;
    this.clock = this.steps = 0;
    this.stepping = false;
    await call("reset", this.desk.stage!);
    this.desk.went = {};
    this.desk.whole = true;
    this.dirty = true;
  }

  async act(id: string, name: string, event: Gesture) {
    const desk = this.desk!, { values, free } = await call("act", desk.stage!, id, name, event);
    if (free.length || Object.keys(values).length) await this.set(id, { ...values, ...Object.fromEntries(free.map(key => [key, undefined])) });
    else this.dirty = true;
  }
  async set(id: string, changed: Record<string, unknown>): Promise<true | void> {
    const desk = this.desk!, node = desk.node(id);
    const { slot, source } = this.example, code = slot ? changed[slot] : undefined, { args, config } = node;
    const next = { args: { ...args }, config: { ...config } };
    let edited = false;
    for (const [key, value] of Object.entries(changed)) {
      const saved = Object.hasOwn(desk.facts[node.kind]?.args ?? {}, key) || Object.hasOwn(args, key) ? next.args : next.config;
      if (JSON.stringify(saved[key]) === JSON.stringify(value)) continue;
      if (value === undefined) delete saved[key]; else saved[key] = value;
      edited = true;
    }
    if (!edited) return;
    Object.assign(node, next);
    if (code === undefined) try {
      await desk.update(false);
    } catch (error) {
      Object.assign(node, { args, config });
      this.dirty = desk.whole = true;
      return this.failed(new Error(`${desk.titles[id]}: ${faultOf(error).message}`));
    }
    this.wrong = undefined;
    this.touchedNames = new Set(Object.keys(changed));
    if (slot && code !== undefined && code !== this.code.trimEnd()) {
      if (code === source?.trimEnd()) this.edits.delete(this.example.id); else this.edits.set(this.example.id, code + "\n");
      this.written();
    }
    if (code !== undefined) await desk.update(false);
    this.dirty = true;
    this.wokeUp?.();
    return true;
  }
  async feed(name: string, values: Record<string, unknown>) {
    const desk = this.desk!, { given } = desk.node(this.id);
    for (const port of this.members(name)) delete given[port];
    Object.assign(given, values);
    await desk.update(false);
    this.dirty = true;
  }
  async monitor(id: string, { binding, monitor }: Action) {
    if (this.window) return;
    const desk = this.desk!, mine = this.window = new Monitor(desk.titles[id], size => desk.arrange({ [id]: monitor }, { [id]: size }).catch(() => {}), () => {
      this.window = undefined;
      this.dirty = true;
      if (this.visible === false) running.delete(this);
      desk.arrange({}, {}).catch(() => {});
    });
    mine.of = desk;
    mine.id = id;
    await this.set(id, { [binding!]: monitor });
  }

  failed(error: unknown) {
    this.wrong = faultOf(error).message;
    this.telling();
  }

  paint() {
    const { desk, fit } = this;
    if (!desk || this.lacks()) return;
    for (const id of desk.ids) {
      const layout = desk.layouts[id], display = desk.displays[id], node = desk.node(id), { kind } = node;
      if (!layout || !display) continue;
      const card = this.cards.get(id) ?? this.cards.set(id, {}).get(id)!, spot = this.spots?.(id) ?? fit;
      const paint = painter({ measure, cap, parts: desk.parts, prints: desk.prints });
      const error = desk.errors[id] ?? display.error, wires = { ...this.wires?.[id], ...Object.fromEntries(Object.keys(node.given).map(port => [">" + port, [this.leads.get(port)?.angle ?? 0]])) };
      const draw = () => paint({ id, plugs: node, layout: desk.layouts[id], display, facts: desk.facts[kind], wires, fault: error, stale: this.staleOf?.(id) ?? !!this.stale, sign: desk.sign(id), held: { config: { ...desk.interfaces[id].config, ...node.config, ...node.args } } });
      const now = draw();
      if (card.dom?.isConnected) card.dom = patch(card.dom, card.tree!, now);
      else {
        card.dom = make(now);
        spot.replaceChildren(card.dom);
      }
      card.tree = now;
      const shape = JSON.stringify(layout.size) + kind;
      if (card.shape !== shape) {
        card.shape = shape;
        this.fitted();
      }
    }
    const { window: shown } = this;
    if (shown && shown.of !== desk) shown.close();
    else if (shown && shown.id in desk.windows) {
      shown.show(desk.windows[shown.id]);
      delete desk.windows[shown.id];
    }
    this.telling();
    this.tied();
    this.painted?.();
  }

  tied() {
    const node = this.pane && this.desk?.node(this.id), dom = this.cards.get(this.id)?.dom;
    if (!node || !dom) return;
    const ports = Object.keys(node.given), frame = this.root.getBoundingClientRect();
    for (const [port, cable] of this.leads) if (!ports.includes(port)) {
      cable.remove();
      this.leads.delete(port);
    }
    for (const port of ports) {
      const chip = this.told.querySelector(`[data-feed="${CSS.escape(this.group(port) ?? port)}"]`), jack = dom.querySelector<Jack>(`.jack[data-port="${CSS.escape(port)}"][data-side="input"]`);
      if (!chip || !jack) continue;
      const from = chip.getBoundingClientRect(), to = jack.getBoundingClientRect(), ends: [number[], number[]] = [[from.right - frame.left - 13, from.top - frame.top + from.height / 2], [to.left - frame.left + to.width / 2, to.top - frame.top + to.height / 2]], at = JSON.stringify([ends, jack.dataset.toward]);
      const cable = this.leads.get(port) ?? this.leads.set(port, new Cable(this.ties ??= this.tying())).get(port)!;
      if (cable.at === at) continue;
      if (cable.lay(...ends, { plugs: [true, false], inlet: jack.dataset.toward })) cable.at = at;
    }
  }
  tying() {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("class", "ties");
    svg.setAttribute("aria-hidden", "true");
    this.root.append(svg);
    return svg;
  }

  staleOf?(id: string): boolean;

  fitted() {
    const node = this.fit.querySelector<HTMLElement>(".node");
    if (!node || this.spots) return;
    if (this.root.matches(".table") && this.root.clientHeight) this.most = Math.max(230, this.root.clientHeight - 420);
    const room = this.bed.clientWidth - 24, scale = Math.min(1, room / node.offsetWidth, (this.most ?? Infinity) / node.offsetHeight);
    this.scale = scale;
    this.fit.style.zoom = scale === 1 ? "" : String(scale);
    this.painted?.();
  }

  counted() {
    const tick = this.desk?.went.tick ?? 0, text = `Tick ${tick}`;
    if (this.counting !== text) this.tick.textContent = this.counting = text;
  }

  telling() {
    this.counted();
    const { desk } = this;
    if (!desk) return;
    const { id } = this, node = desk.node(id), note = desk.note(id), spec = desk.interfaces[id], error = desk.errors[id] ?? desk.displays[id]?.error, wrong = Object.values(desk.wrong[id] ?? {})[0] ?? this.wrong;
    const fault = error || wrong || "", line = this.example.slot ? desk.displays[id]?.code_error?.place?.[0] : note.fell?.[0], shown = JSON.stringify([note.got, note.gave, note.kept, node.given, fault, line, this.stale, desk.outside]);
    if (this.shownNote !== shown) {
      this.shownNote = shown;
      const row = (name: string, parts: Content) => el("div", null, el("dt", null, name), el("dd", null, parts)), value = (port: string, said?: string) => [el("b", null, port), " ", said];
      const { groups = {} } = spec, gets = [...new Set([...Object.keys(spec.inputs).map(port => this.group(port) ?? port), ...Object.keys(groups)])], gives = Object.keys(spec.outputs), nothing = note.gave === null;
      const chip = (port: string) => {
        const wired = this.members(port).some(port => port in node.given), many = port in groups;
        return el("button", { type: "button", class: wired ? "value wired" : "value", "data-feed": port, "data-word": port, title: wired ? many ? "Cables bring these values. Click to change them." : "A cable brings this value. Click to change it." : many ? "Click to plug in a cable for every value." : "Click to plug in a cable with another value." }, value(port, note.got?.[port] ?? (many ? "[]" : "null")));
      };
      const tree = el("dl", null,
        gets.length > 0 && row("Gets", gets.map(chip)),
        this.outer(desk.outside),
        gives.length > 0 && row("Gives", gives.map((port, i) => nothing ? el("span", { class: "value", style: i > 0 ? "visibility:hidden" : undefined }, "null") : el("span", { class: "value", "data-word": port }, value(port, note.gave?.[port] ?? "null")))),
        note.kept && row("Keeps", el("span", { class: "value" }, note.kept)));
      if (this.toldTree && this.told.firstChild) patch(this.told.firstChild, this.toldTree, tree);
      else this.told.replaceChildren(make(tree));
      this.toldTree = tree;
      if (!this.stale) this.complain(fault, error && line && this.example.title, line, this.pane);
    }
    const fell = error && line ? { [line]: plain(error) } : {};
    if (!this.stale && JSON.stringify(fell) !== JSON.stringify(this.lines)) {
      this.lines = fell;
      this.written();
    }
  }

  outer({ controls = [], driven = [] }: Partial<Outside> = {}) {
    controls = controls.filter(control => !Object.hasOwn(facts, control));
    if (!controls.length && !driven.length) return false;
    return el("div", null, el("dt", null, "Outside"), el("dd", null,
      controls.map(control => el("label", { class: "value turn" }, el("b", null, control), el("input", { type: "range", min: "0", max: "1", step: "0.01", value: "0", "data-turn": control }))),
      driven.map(([control, value]) => el("span", { class: "value" }, el("b", null, control), " ", value))));
  }
  tell(wheel?: number) {
    const controls = this.desk?.outside?.controls;
    if (!controls?.some(name => Object.hasOwn(facts, name))) return;
    listen(controls);
    const changes = news(this.bed, [this.bed.clientWidth * devicePixelRatio, this.bed.clientHeight * devicePixelRatio], controls, this.desk!.touched ??= {}, wheel);
    for (const [name, value] of Object.entries(changes)) this.supply(name, unpack(name, value));
  }
  async supply(control: string, value: unknown) {
    await call("turn", this.desk!.stage!, control, value);
    this.dirty = true;
  }

  complain(said: string, file?: string | number, line?: string | number, pane?: Pane) {
    this.fault.hidden = !said;
    this.fault.$go = line && pane ? () => { pane.seen(+line, +line); if (thumb.matches) pane.writing(true); else pane.pad.focus({ preventScroll: true }); } : undefined;
    const place = document.createElement("code");
    place.textContent = file ? `${file}${line ? `, line ${line}` : ""}` : "";
    this.fault.replaceChildren(plain(said), ...file ? [place] : []);
  }

  broken(fault: string, { line }: Place = {}) {
    this.stale = plain(fault);
    this.lines = line ? { [line]: this.stale } : {};
    this.shownNote = undefined;
    this.complain(this.stale, this.example.title, line, this.pane);
    this.written();
    this.paint();
  }

  written() {
    const { example } = this, changed = this.edits.has(example.id);
    this.pane.write(this.code, { title: example.title, fresh: changed ? undefined : new Set(example.fresh), faults: this.lines, changed, locked: !example.own && !example.slot, language: example.language });
  }

  later(act: () => void) {
    this.turn = undefined;
    clearTimeout(this.typing);
    this.typing = window.setTimeout(act, 300);
  }
  typed(source: string) {
    if (source === this.example.source) this.edits.delete(this.example.id); else this.edits.set(this.example.id, source);
    this.written();
    this.later(() => this.retyped());
  }
  retyped() {
    const { slot } = this.example;
    if (slot && this.desk) this.set(this.id, { [slot]: this.code.trimEnd() });
    else this.open(false);
    document.dispatchEvent(new CustomEvent("coded", { detail: { id: this.example.id, source: this.code } }));
  }

  spoken(said: string) {
    const source = this.code, line = (at: number) => source.slice(0, at).split("\n").length, found = new Set<number>(), word = coreOf(said), simple = word !== undefined && word === bare(said);
    if (!simple) for (let at = source.indexOf(said); at >= 0; at = source.indexOf(said, at + 1)) for (let i = line(at); i <= line(at + said.length - 1); i++) found.add(i);
    if (found.size) return { lines: found };
    const place = simple && !this.example.slot ? cut(source, word) : null;
    if (place) for (let i = line(place.from); i <= line(place.to); i++) found.add(i);
    const at = simple ? `[data-word="${CSS.escape(word)}"]` : `[data-name="${CSS.escape(said.replace(/\(.*$/s, ""))}"]`;
    for (const [i, row] of this.pane.rows.entries()) if (row.querySelector(at)) found.add(i + 1);
    return { lines: found, place: place && [line(place.from), line(place.to)] };
  }

  partsOf(lines: Set<number>) {
    const parts = this.desk?.notes[this.desk.node(this.id)?.kind]?.parts ?? {}, near: [string, number][] = [];
    for (const [at, own] of Object.entries(parts)) {
      const rank = own.findIndex(line => lines.has(line));
      if (rank >= 0) near.push([at.split("#")[0], rank]);
    }
    const best = Math.min(...near.map(([, rank]) => rank)), found = new Set(near.filter(([, rank]) => rank === best).map(([at]) => at));
    const dom = this.cards.get(this.id)?.dom, places = [...found].map(at => at.includes(":") ? dom?.querySelector(`[data-at="${at}"]`) : dom?.querySelector(`[data-path="${at}"]`)).filter(place => !!place);
    return places.filter(place => !places.some(other => other !== place && other.contains(place)));
  }

  targets(said: string) {
    const dom = this.cards.get(this.id)?.dom, word = coreOf(said), shown = /^(ui|instruments|p|draw)\./.test(said);
    if (!dom) return [];
    const jacks = word && !shown ? [...dom.querySelectorAll<Jack>(".jack")].filter(({ dataset: { port, side } }) => port === word || side === "input" && this.group(port) === word) : [];
    const bound = word ? [...dom.querySelectorAll<Control>(".part")].filter(part => boundTo(part.$part).includes(word)) : [], field = word ? dom.querySelector(`[data-field="${CSS.escape(word)}"]`) : null;
    const outer = bound.filter(part => !bound.some(other => other !== part && other.contains(part)));
    if (jacks.length || outer.length || field) return [...jacks, ...outer, field].filter(part => part !== null);
    const { lines, place } = this.spoken(said);
    if (!place && word === bare(said)) return [];
    return this.partsOf(new Set(place ? Array.from({ length: place[1] - place[0] + 1 }, (_, i) => place[0] + i) : lines));
  }

  light({ lines = new Set(), parts = [] }: { lines?: Set<number>; parts?: (Element | null)[] } = {}, scroll?: boolean) {
    this.pane.light(lines);
    this.haloed(parts);
    if (scroll && lines.size) this.pane.seen(Math.min(...lines), Math.max(...lines));
  }
  haloed(parts: (Element | null)[]) {
    const frame = this.fit.getBoundingClientRect();
    this.halos ??= [];
    while (this.halos.length < parts.length) this.halos.push(Object.assign(document.createElement("i"), { className: "halo" }));
    for (const [i, halo] of this.halos.entries()) {
      const part = parts[i];
      if (!part) {
        halo.remove();
        continue;
      }
      const box = part.getBoundingClientRect(), round = part.classList.contains("jack"), whole = part.classList.contains("node"), unit = 1 / this.scale, grow = (round || whole ? 5 : 3) * Math.max(1, unit * 0.7);
      halo.style.cssText = `left:${(box.left - frame.left) / this.scale - grow}px;top:${(box.top - frame.top) / this.scale - grow}px;width:${box.width / this.scale + 2 * grow}px;height:${box.height / this.scale + 2 * grow}px;border-radius:${round ? "50%" : whole ? "18px" : "8px"};border-width:${2.5 * Math.max(1, unit)}px`;
      if (halo.parentNode !== this.fit) this.fit.append(halo);
    }
  }

  point(word: string) {
    const { lines, place } = this.spoken(word), parts = this.targets(word);
    this.light({ lines, parts });
    if (lines.size) this.pane.seen(place?.[0] ?? Math.min(...lines), place?.[1] ?? Math.min(...lines));
    return { lines, parts };
  }

  linked() {
    const clear = () => { if (this.pinned === undefined) this.light(); };
    const over = (target: EventTarget | null) => {
      if (!(target instanceof Element)) return;
      const port = target.closest<Jack>("[data-port]"), part = target.closest<Control>("[data-at], [data-path]");
      if (port) return this.light({ lines: this.spoken(port.dataset.side === "input" && this.group(port.dataset.port) || port.dataset.port).lines, parts: [this.fit.querySelector(`.jack[data-port="${CSS.escape(port.dataset.port)}"][data-side="${port.dataset.side}"]`)].filter(Boolean) }, true);
      if (!part) return clear();
      const lines = this.linesOf(part);
      this.light({ lines, parts: [] }, true);
    };
    this.fit.addEventListener("pointerover", ({ target, pointerType }) => { if (pointerType !== "touch" && !this.fit.classList.contains("held")) over(target); });
    this.fit.addEventListener("click", ({ target }) => { if (thumb.matches) over(target); });
    this.fit.addEventListener("pointerleave", clear);
    const { scroller } = this.pane;
    const point = (event: MouseEvent) => {
      const { line, word } = this.pane.spot(event), key = line + " " + word;
      if (this.hovered === key) return;
      this.hovered = key;
      if (!line) return clear();
      const named = word ? this.targets(word) : undefined;
      this.light({ lines: new Set([line]), parts: named?.length ? named : this.partsOf(new Set([line])) });
    };
    scroller.addEventListener("pointermove", event => { if (event.pointerType !== "touch" && !event.buttons) point(event); });
    scroller.addEventListener("click", event => { if (thumb.matches) point(event); });
    scroller.addEventListener("pointerleave", () => { this.hovered = undefined; clear(); });
    this.told.addEventListener("click", event => {
      if (!(event.target instanceof Element)) return;
      const chip = event.target.closest<HTMLElement>("[data-feed]");
      if (chip) this.feeding(chip.dataset.feed!);
    });
    this.told.addEventListener("input", ({ target }) => { if (target instanceof HTMLInputElement && target.dataset.turn && this.desk) this.supply(target.dataset.turn, +target.value); });
    this.fit.addEventListener("click", ({ target }) => {
      if (!(target instanceof Element)) return;
      const jack = target.closest<Jack>('.jack[data-side="input"]');
      if (jack && !target.closest(".entry")) this.feeding(jack.dataset.port);
    });
  }

  linesOf(part: Control, id = this.id) {
    const note = this.desk?.notes[this.desk.node(id)?.kind], parts = note?.parts ?? {}, found = new Set<number>(), at = part.dataset.at ?? part.dataset.path;
    let key = at;
    while (key && !parts[key]) key = /[.:/]/.test(key) ? key.replace(/[.:/][^.:/]*$/, "") || "" : "";
    for (const [place, lines] of Object.entries(parts)) if (place === key || place.startsWith(at + "#") || place.startsWith(key + ":#")) lines.forEach(line => found.add(line));
    for (const bound of boundTo(part.$part ?? {})) for (const line of note?.reads[bound] ?? []) found.add(line);
    return found;
  }

  feeding(port: string) {
    if (!this.desk) return;
    const group = this.group(port), name = group ?? port, { given, kind } = this.desk.node(this.id), wired = this.members(name).filter(port => port in given), got = this.desk.notes[kind]?.got?.[name] ?? "";
    const read = (text: string, other?: unknown): unknown => { try { return JSON.parse(text); } catch { return other; } }, field = document.createElement("form");
    field.className = "feed";
    field.innerHTML = `<label><b></b><input spellcheck="false" autocomplete="off"></label><button type="submit">Plug in</button><button type="button">Pull out</button>`;
    field.querySelector("b")!.textContent = name;
    const [input] = field.getElementsByTagName("input"), [, out] = field.getElementsByTagName("button");
    input.value = !wired.length || group && read(got) ? got : JSON.stringify(group ? wired.map(port => given[port]) : given[name]);
    out.hidden = !wired.length;
    this.tape.querySelector(".feed")?.remove();
    this.told.after(field);
    input.focus({ preventScroll: true });
    input.select();
    const over = () => field.remove();
    out.addEventListener("click", () => { this.feed(name, {}); over(); });
    field.addEventListener("keydown", event => { event.stopPropagation(); if (event.key === "Escape") over(); });
    field.addEventListener("focusout", ({ relatedTarget }) => { if (!(relatedTarget instanceof Node) || !field.contains(relatedTarget)) setTimeout(over, 120); });
    field.addEventListener("submit", event => {
      event.preventDefault();
      const text = input.value.trim(), value = read(text, group ? read(`[${text}]`, [text]) : text || null);
      this.feed(name, group ? Object.fromEntries([value].flat().map((one, i) => [name + i, one])) : { [name]: value });
      over();
    });
  }

  say(dom: Element, text: string) {
    const box = dom.getBoundingClientRect(), frame = this.fit.getBoundingClientRect(), note = Object.assign(document.createElement("span"), { className: "say", textContent: text });
    note.style.cssText = `left:${(box.left + box.width / 2 - frame.left) / this.scale}px;top:${(box.top - frame.top) / this.scale - 8}px;transform:scale(${1 / this.scale})`;
    this.fit.querySelector(".say")?.remove();
    this.fit.append(note);
    setTimeout(() => note.remove(), 2200);
  }
  touched(dom: Control) {
    if (this.pane && boundTo(dom.$part).length) this.light({ lines: this.linesOf(dom), parts: [] }, true);
  }
}
