import type { Calls, Example, Files } from "./engine/api.js";
import type { Control, End, Group, Jack, Places, Wire } from "./engine/view.js";
import type { Desk } from "./engine/desk.js";
import type { Layouts } from "./floor.js";
import type { Path } from "./json.js";
import { Bench, faultOf, key, measure, where, type Fault, type Place, type Sample } from "./bench.js";
import { Cable, lead } from "./cables.js";
import { ask, ready } from "./gemma.js";
import { boundTo, html, make, painter, patch } from "./card.js";
import { fresh } from "./code.js";
import { arranged, cabled, frame, landing, NARROW, nested, stacked } from "./floor.js";
import { mapped } from "./json.js";
import { opened } from "./engine/sheet.js";
import { call } from "./live.js";
import { Pane, saved, slim, still, thumb } from "./pane.js";
import { running } from "./runs.js";
import { zip } from "./zip.js";

type Look = "far" | "close";
type Side = "input" | "output";
type Read = ReturnType<typeof mapped>;
interface Spot extends HTMLElement { dataset: DOMStringMap & { id: string } }
const MAP = "workspace.json", clamp = (n: number, low: number, high: number) => Math.max(low, Math.min(high, n));
const projected = (shelf: Files) => {
  const source = shelf[MAP];
  try {
    const { positions, ...project } = opened(ask, source);
    return { positions, project: { ...project, source, files: running(shelf) } };
  } catch (error) { throw Object.assign(faultOf(error), { file: MAP }); }
};
const kept = (title: string, files: Files) => {
  const name = title.replace(/\s+/g, "-");
  saved(name + ".zip", zip(Object.fromEntries(Object.entries(files).map(([file, text]) => [`${name}/${file}`, text]))));
};
const same = (a: End, b: End) => a.node === b.node && a.port === b.port;

export class Floor extends Bench {
  declare panes: Map<string, Pane>;
  declare sets: Record<Look, Places>;
  declare rails: Record<Look, Layouts>;
  declare ropes: Record<Look, SVGSVGElement>;
  declare frames: Map<string, HTMLElement>;
  declare spotOf: Map<string, HTMLElement>;
  declare groups: Group[];
  declare over: boolean;
  declare near: boolean;
  declare held: boolean;
  declare strayed: boolean;
  declare homes: Map<string, number[]>;
  declare camera: { x: number; y: number } | null;
  declare front: Element;
  declare roof: HTMLElement;
  declare whole: HTMLButtonElement;
  declare shelf: Files;
  declare pack: ReturnType<typeof nested>;
  declare kept?: Record<string, Record<string, unknown>>;
  declare cables?: Wire[];
  declare asked?: Places;
  declare origin?: number[];
  declare glide?: number;
  declare staleKind?: string;
  declare aimed?: Jack;
  declare fileLines: Record<string, Record<number, string>>;

  stand() {
    const { root } = this;
    Object.assign(this, { bed: root.querySelector(".canvas"), fit: root.querySelector(".world"), panes: new Map(), sets: { far: {}, close: {} }, rails: { far: {}, close: {} }, frames: new Map(), groups: [], over: false, wires: {}, spotOf: new Map(), homes: new Map(), camera: null });
    const rope = (look: Look) => this.fit.querySelector<SVGSVGElement>(".cables." + look)!;
    this.ropes = { far: rope("far"), close: rope("close") };
    const front = this.svg.cloneNode();
    if (!(front instanceof Element)) throw new Error("Missing cable layer");
    this.front = front;
    this.front.setAttribute("class", "cables front");
    this.fit.append(this.front);
    this.roof = document.createElement("div");
    this.roof.className = "roof";
    const keys = this.keyed(), sizes = Object.assign(document.createElement("div"), { className: "keys sizes" }), zoom = (by: number) => () => this.zoomed(this.scale * by);
    this.whole = key("all", "Show all", () => this.turned(slim.matches && !this.over));
    sizes.append(key("less", "Smaller", zoom(1 / 1.35)), key("more", "Larger", zoom(1.35)), this.whole);
    const take = Object.assign(document.createElement("button"), { type: "button", className: "take", textContent: "Download project" });
    take.addEventListener("click", () => this.taken());
    this.roof.append(keys, sizes, take);
    root.prepend(this.roof);
    this.bed.after(this.faulty());
    this.fault.classList.add("told");
    for (const glass of root.querySelectorAll<HTMLElement>(".glass[data-file]")) {
      const file = glass.dataset.file!;
      this.panes.set(file, new Pane(glass, source => this.typedFile(source, file), () => this.typedFile(this.example.shelf?.[file] ?? "", file)));
    }
    slim.addEventListener("change", () => this.turned(false));
    this.panned();
    this.cabling();
  }

  get look(): Look { return slim.matches && !this.over ? "close" : "far"; }
  get places() { return this.sets[this.look]; }
  get svg() { return this.ropes[this.look]; }

  spots(id: string) { return this.spotOf.get(id); }

  async load(example: Sample) {
    this.example = example;
    this.shelf = { ...example.shelf };
    this.clearLines();
    this.clock = example.time;
    this.groups = example.groups ?? [];
    for (const spot of this.fit.querySelectorAll<Spot>(".spot")) {
      (spot.matches(".frame") ? this.frames : this.spotOf).set(spot.dataset.id, spot);
      this.sets.far[spot.dataset.id] = ["--x", "--y"].map(name => parseFloat(spot.style.getPropertyValue(name)));
    }
    if (example.laid) this.rails.far = example.laid.far;
    this.packed(example.cables, undefined, example.laid?.close);
    this.written();
    this.fitted();
    try { await Promise.all([ready(), ...this.groups.length ? ["700 16px 'Noto Sans'", "400 10.5px 'Adwaita Sans'"].map(font => document.fonts.load(font)) : []]); } catch { return this.refused(); }
    await this.open(true);
  }

  clearLines() { this.fileLines = {}; }

  sizeOf(id: string) {
    const { offsetWidth, offsetHeight } = this.spotOf.get(id) ?? {};
    return this.rails[this.look][id]?.size ?? this.desk?.layouts[id]?.size ?? [offsetWidth || 300, offsetHeight || 160];
  }
  get layouts() { return { ...this.desk!.layouts, ...this.rails[this.look] }; }
  terminals = (group: Group, window: number[]) => ask("terminals", this.desk!.interfaces[group.id], group.name, window)!;
  packed(cables: Wire[], ids = [...this.spotOf.keys()], pack = nested(stacked, ids, cables, Object.fromEntries(ids.map(id => [id, this.sizeOf(id)])), this.groups, this.terminals)) {
    this.pack = pack;
    this.sets.close = this.pack.places;
    this.rails.close = this.pack.layouts;
  }

  given(): Example {
    const { example } = this;
    if (!example.shelf) return { nodes: example.nodes.map(node => ({ ...node, config: this.kept?.[node.id] ?? node.config })), cables: this.cables ?? example.cables, files: example.files };
    const { positions, project } = projected(this.shelf);
    this.asked = positions;
    return project;
  }

  async blamed(fault: Fault, desk?: Desk): Promise<Place> {
    if (fault.file) return { file: fault.file, line: fault.line };
    const kind = Object.keys(desk?.faults ?? {})[0], file = `nodes/${kind}.js`;
    if (!desk || !this.shelf[file]) return {};
    return { file, line: /\.js:(\d+)/.exec(desk.faults[kind])?.[1] ?? await where(this.shelf[file]).catch(() => undefined) };
  }

  placed() {
    const desk = this.desk!, { ids, groups } = desk, asked: Places = groups.length ? {} : this.asked ?? {}, known = ids.filter(id => asked[id] && !this.spotOf.get(id)?.classList.contains("afloat"));
    this.groups = groups;
    if (known.length) {
      const least = [0, 1].map(way => Math.min(...known.map(id => asked[id][way])));
      this.origin ??= least;
      for (const id of known) this.sets.far[id] = asked[id].map((n, way) => n - this.origin![way]);
    }
    const sizes = Object.fromEntries(ids.map(id => [id, desk.layouts[id]?.size ?? this.sizeOf(id)])), lost = ids.filter(id => groups.length || !this.sets.far[id]);
    if (lost.length) {
      const { places, layouts } = nested(arranged, ids, desk.cables, sizes, groups, this.terminals);
      if (groups.length) this.sets.far = places; else for (const id of lost) this.sets.far[id] = places[id];
      this.rails.far = layouts;
    }
    for (const [id, spot] of this.spotOf) if (!ids.includes(id)) {
      spot.remove();
      this.spotOf.delete(id);
      this.cards.delete(id);
    }
    this.packed(desk.cables, ids);
    for (const id of ids) {
      if (!this.spotOf.has(id)) this.spotOf.set(id, this.fit.appendChild(Object.assign(document.createElement("div"), { className: "spot" })));
      const spot = this.spotOf.get(id)!, { far, close } = this.sets;
      spot.dataset.id = id;
      for (const [i, name] of ["--x", "--y", "--a", "--b"].entries()) spot.style.setProperty(name, [...far[id], ...close[id]][i] + "px");
    }
    this.framed();
    if (this.look === "close" && !this.strayed) this.camera = null;
  }
  framed() {
    for (const [id, dom] of this.frames) if (!this.groups.some(group => group.id === id)) {
      dom.remove();
      this.frames.delete(id);
    }
    for (const { id } of this.groups) {
      if (!this.frames.has(id)) this.frames.set(id, Object.assign(document.createElement("div"), { className: "spot frame" }));
      const dom = this.frames.get(id)!, { far, close } = this.sets, values = [...far[id], ...close[id], ...this.rails.far[id].size, ...this.rails.close[id].size];
      dom.dataset.id = id;
      for (const [i, name] of ["x", "y", "a", "b", "w", "h", "c", "e"].entries()) dom.style.setProperty("--" + name, values[i] + "px");
      if (!dom.isConnected) this.fit.prepend(dom);
    }
  }

  paint() {
    if (this.desk?.laid) {
      this.desk.laid = false;
      this.placed();
      this.route();
      this.fitted();
    }
    super.paint();
  }

  route() {
    const desk = this.desk!, { wires, cables } = cabled(given => lead(given)!, desk.cables, this.places, this.layouts);
    this.wires = wires;
    for (const group of this.groups) this.frames.get(group.id)!.innerHTML = html(frame(group, this.layouts, wires));
    this.svg.replaceChildren(...cables.map(make));
  }

  extent() {
    const boxes = [...this.spotOf.keys(), ...this.frames.keys()].map(id => [...this.places[id], ...this.places[id].map((n, i) => n + this.sizeOf(id)[i])]), edge = (i: number, pick: typeof Math.min) => pick(...boxes.map(box => box[i]));
    return [edge(0, Math.min), edge(1, Math.min), edge(2, Math.max), edge(3, Math.max)];
  }

  fitted() {
    if (!this.spotOf?.size) return;
    const { bed } = this, wide = bed.clientWidth;
    if (!this.camera) {
      this.engaged(this.strayed = false);
      if (this.look === "close") {
        const { first, size: [, tall], columns } = this.pack, next = columns!.length > 1 ? NARROW.next : 0;
        this.scale = Math.min(1, (wide - 2 * NARROW.edge - next) / first!);
        bed.style.height = Math.round(tall * this.scale + 2 * NARROW.roof) + "px";
        this.camera = { x: (wide - next - first! * this.scale) / 2, y: NARROW.roof };
      } else {
        const [left, top, right, bottom] = this.extent(), [across, down] = [right - left, bottom - top], pad = this.over ? 12 : 48;
        this.scale = clamp(Math.min((wide - 2 * pad) / across, (innerHeight - 190) / down), this.over ? 0.1 : 0.3, 1);
        bed.style.height = Math.round(this.scale * down + 72) + "px";
        this.camera = { x: Math.max(pad, (wide - this.scale * across) / 2) - this.scale * left, y: 30 - this.scale * top };
      }
    }
    this.looked();
  }
  get far() { return slim.matches ? this.over : thumb.matches && this.scale < 0.42; }
  engaged(on: boolean) {
    this.near = on;
    this.bed.classList.toggle("near", on);
  }
  turned(over: boolean) {
    this.over = over;
    this.camera = null;
    this.bed.classList.toggle("entire", over);
    this.whole.setAttribute("aria-pressed", String(over));
    if (!this.spotOf.size) return;
    if (this.desk) {
      this.route();
      super.paint();
    }
    this.fitted();
    if (!still.matches) this.fit.animate({ opacity: [0, 1] }, { duration: 160 });
  }
  gliding() {
    this.fit.classList.add("gliding");
    clearTimeout(this.glide);
    this.glide = window.setTimeout(() => this.fit.classList.remove("gliding"), 320);
  }
  stops() {
    const wide = this.bed.clientWidth, { scale, pack: { columns } } = this;
    if (!columns || columns.length < 2) return [this.camera!.x];
    const last = columns.at(-1)!, end = wide - NARROW.edge - scale * (last.x + last.wide), found = columns.flatMap(({ x, wide: w }) => [NARROW.edge - scale * x, ...scale * w > wide - 2 * NARROW.edge ? [wide - NARROW.edge - scale * (x + w)] : []]);
    return [...found.filter(at => at > end), end];
  }
  landed(speed: number) {
    const stops = this.stops(), aim = this.camera!.x + clamp(speed * 260, -this.bed.clientWidth, this.bed.clientWidth);
    this.camera!.x = stops.toSorted((a, b) => Math.abs(a - aim) - Math.abs(b - aim))[0];
    this.gliding();
    this.looked();
  }
  visit(id: string) {
    if (slim.matches) {
      this.turned(false);
      const outer = (id: string): { x: number } => this.pack.columns!.find(({ ids }) => ids.includes(id)) ?? outer(this.groups.find(({ members }) => members.includes(id))!.id);
      const { x } = outer(id), stops = this.stops(), aim = NARROW.edge - this.scale * x;
      this.camera!.x = stops.toSorted((a, b) => Math.abs(a - aim) - Math.abs(b - aim))[0];
      return this.looked();
    }
    const [x, y] = this.places[id], [w, h] = this.sizeOf(id), { clientWidth: wide, clientHeight: high } = this.bed;
    this.scale = clamp(Math.min((wide - 32) / w, (high - 28) / h), 0.5, 1);
    this.camera = { x: (wide - this.scale * w) / 2 - this.scale * x, y: Math.max(14, (high - this.scale * h) / 2) - this.scale * y };
    this.engaged(true);
    this.gliding();
    this.looked();
  }
  shown(visible: boolean) {
    super.shown(visible);
    if (!visible && this.near) this.turned(this.over);
  }
  looked() {
    this.fit.style.transform = `translate(${this.camera!.x}px,${this.camera!.y}px) scale(${this.scale})`;
  }
  zoomed(zoom: number, at = [this.bed.clientWidth / 2, this.bed.clientHeight / 2]) {
    const next = clamp(zoom, 0.1, 1.6), { x, y } = this.camera!;
    this.camera = { x: at[0] - (at[0] - x) * next / this.scale, y: at[1] - (at[1] - y) * next / this.scale };
    this.scale = next;
    this.strayed = true;
    if (slim.matches) this.engaged(true);
    this.looked();
  }

  panned() {
    const { bed } = this;
    bed.addEventListener("wheel", event => {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      const box = bed.getBoundingClientRect();
      this.zoomed(this.scale * Math.exp(-event.deltaY * 0.0022), [event.clientX - box.left, event.clientY - box.top]);
    }, { passive: false });
    let two: ReturnType<typeof span> | undefined;
    const span = ({ touches: [a, b] }: TouchEvent) => {
      const box = bed.getBoundingClientRect();
      return { far: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), at: [(a.clientX + b.clientX) / 2 - box.left, (a.clientY + b.clientY) / 2 - box.top] };
    };
    bed.addEventListener("touchstart", event => { two = event.touches.length === 2 && this.camera ? span(event) : undefined; }, { passive: true });
    bed.addEventListener("touchend", () => { two = undefined; }, { passive: true });
    bed.addEventListener("touchmove", event => {
      if (!two || event.touches.length !== 2) return;
      event.preventDefault();
      const now = span(event);
      this.camera = { x: this.camera!.x + now.at[0] - two.at[0], y: this.camera!.y + now.at[1] - two.at[1] };
      this.zoomed(this.scale * now.far / two.far, now.at);
      two = now;
    }, { passive: false });
    bed.addEventListener("click", ({ target }) => {
      const spot = this.far && target instanceof Element && target.closest<Spot>(".spot");
      if (spot) this.visit(spot.dataset.id);
    });
    bed.addEventListener("pointerdown", event => {
      const { target, pointerId, clientX, clientY, pointerType } = event;
      if (!(target instanceof Element) || event.button || event.defaultPrevented || !this.camera || !this.far && target.closest("textarea, input, .jack, .part[data-live], [data-field]")) return;
      const node = pointerType === "mouse" && this.look === "far" && !this.over && !this.groups.length && target.closest<Spot>(".spot"), from = node ? [...this.places[node.dataset.id]] : [this.camera!.x, this.camera!.y], snaps = this.look === "close" && !this.near, stops = snaps ? this.stops() : [];
      const home = node ? this.homes.get(node.dataset.id) ?? from : from;
      if (node) this.homes.delete(node.dataset.id);
      let was = [event.timeStamp, clientX], speed = 0;
      if (pointerType === "mouse") event.preventDefault();
      const move = (event: PointerEvent) => {
        if (event.pointerId !== pointerId || two) return;
        const way = [event.clientX - clientX, event.clientY - clientY];
        if (node && !node.classList.contains("lifted") && Math.hypot(...way) < 4) return;
        this.fit.classList.remove("gliding");
        if (node) {
          bed.classList.add("held");
          node.classList.add("lifted", "afloat");
          this.moved(node.dataset.id, from.map((n, i) => n + way[i] / this.scale));
        } else {
          const x = from[0] + way[0], spent = event.timeStamp - was[0];
          if (spent > 0) speed = 0.6 * speed + 0.4 * (event.clientX - was[1]) / spent;
          was = [event.timeStamp, event.clientX];
          this.camera = snaps ? { x: clamp(x, Math.min(...stops) - 44, Math.max(...stops) + 44), y: this.camera!.y } : { x, y: pointerType === "mouse" || this.near ? from[1] + way[1] : this.camera!.y };
          this.strayed = true;
          this.looked();
        }
      };
      const over = (event: KeyboardEvent | PointerEvent) => {
        if ("key" in event ? event.key !== "Escape" || !node : event.pointerId !== pointerId) return;
        bed.classList.remove("held");
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", over);
        window.removeEventListener("pointercancel", over);
        window.removeEventListener("keydown", over);
        const lifted = !!node && node.classList.contains("lifted");
        if (node && (lifted || home !== from)) this.settled(node.dataset.id, home, lifted && event.type === "pointerup");
        if (snaps && this.camera!.x !== from[0]) this.landed(event.timeStamp - was[0] > 80 ? 0 : speed);
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", over);
      window.addEventListener("pointercancel", over);
      window.addEventListener("keydown", over);
    });
  }

  moved(id: string, place: number[]) {
    if (!this.desk) return;
    this.sets.far[id] = place;
    const spot = this.spotOf.get(id)!;
    for (const [i, name] of ["--x", "--y"].entries()) spot.style.setProperty(name, place[i] + "px");
    this.route();
    this.dirty = this.desk.whole = true;
  }

  settled(id: string, home: number[], dropped: boolean) {
    if (!this.desk) return;
    const { homes, places } = this, spot = this.spotOf.get(id)!, from = places[id], others = [...this.spotOf.keys()].filter(other => other !== id);
    const place = dropped ? landing(home, this.sizeOf(id), from, others.map(other => [...homes.get(other) ?? places[other], ...this.sizeOf(other)])) : home;
    const start = performance.now(), span = still.matches ? 0 : 300;
    homes.set(id, place);
    spot.classList.remove("lifted");
    const glide = (now: number) => {
      if (homes.get(id) !== place || !this.spotOf.has(id)) return;
      const left = span ? (1 - clamp((now - start) / span, 0, 1)) ** 3 : 0;
      this.moved(id, place.map((n, i) => n + (from[i] - n) * left));
      if (left) return requestAnimationFrame(glide);
      homes.delete(id);
      spot.classList.remove("afloat");
    };
    glide(start);
    if (place === home) return;
    this.origin ??= [0, 0];
    this.asked = { ...this.asked, [id]: place.map((n, way) => n + this.origin![way]) };
    const { path } = this.desk.node(id);
    this.rewrite([...path!, "at"]);
  }

  rewrite(path?: Path) {
    if (!this.example.shelf || !this.desk || this.desk.source !== this.shelf[MAP]) return;
    this.shelf[MAP] = this.desk.source = ask("write", { ...this.desk.edits(), positions: this.asked })!;
    this.written();
    const { span } = mapped(this.shelf[MAP]), found = path && span(...path);
    if (found) {
      this.lit(MAP, found);
      this.panes.get(MAP)?.seen(found.from, found.to, false);
    }
  }

  async set(id: string, changed: Record<string,unknown>) {
    if (!await super.set(id, changed)) return;
    const { config, path } = this.desk!.node(id);
    if (!this.example.shelf) (this.kept ??= {})[id] = { ...config };
    this.rewrite([...path!, "settings", Object.keys(changed)[0]]);
  }

  written() {
    for (const [file, pane] of this.panes) {
      const old = this.example.shelf?.[file] ?? "", now = this.shelf[file], changed = now !== old;
      pane.write(now, { title: file, fresh: changed ? fresh(old, now) : undefined, faults: this.fileLines[file], changed });
    }
  }

  typedFile(source: string, file: string) {
    this.shelf[file] = source;
    this.written();
    clearTimeout(this.typing);
    this.typing = window.setTimeout(() => this.open(true), 300);
  }

  telling() {
    this.counted();
    const { desk } = this;
    if (!desk || this.stale) return;
    const wrong = Object.values(desk.wrong).flatMap(ports => Object.values(ports))[0], broke = desk.ids.find(id => desk.errors[id] ?? desk.displays[id]?.error), said = broke && (desk.errors[broke] ?? desk.displays[broke].error);
    const text = this.wrong ?? wrong ?? (said ? `${desk.titles[broke!]}: ${said}` : ""), kind = broke && desk.node(broke).kind, line = kind ? desk.notes[kind]?.fell?.[0] : undefined, lines = said && line && this.panes.has(`nodes/${kind}.js`) ? { [`nodes/${kind}.js`]: { [line]: said } } : {};
    this.complain(text, said && line && `nodes/${kind}.js`, line, this.panes.get(`nodes/${kind}.js`));
    if (JSON.stringify(lines) !== JSON.stringify(this.fileLines)) {
      this.fileLines = lines;
      this.written();
    }
  }

  broken(fault: string, { file, line }: Place = {}) {
    this.stale = String(fault).split("\n    at ")[0].replace(/^SyntaxError: /, "");
    this.staleKind = /^nodes\/(.+)\.js$/.exec(file ?? "")?.[1];
    this.fileLines = file && line ? { [file]: { [line]: this.stale } } : {};
    this.complain(this.stale, file, line, file ? this.panes.get(file) : undefined);
    this.written();
    super.paint();
  }
  staleOf(id: string) { return !!this.stale && this.desk!.node(id).kind === this.staleKind; }

  lit(file: string, { from, to } = { from: 1, to: 0 }) {
    this.panes.get(file)?.light(new Set(Array.from({ length: to - from + 1 }, (_, i) => from + i)));
  }
  quiet() {
    for (const pane of this.panes.values()) {
      pane.light(new Set());
      pane.glass.classList.remove("on");
    }
    this.haloed([]);
    for (const cable of this.svg.querySelectorAll(".on")) cable.classList.remove("on");
  }

  pathOf({ to: { node, port } }: Wire) {
    const [id, leaving] = node.split("/"), { path } = this.desk!.node(id) ?? this.groups.find(group => group.id === id)!;
    return [...path!, leaving ? "outputs" : "inputs", port];
  }

  linked() {
    const map = () => { try { return mapped(this.shelf[MAP]); } catch { return null; } };
    const show = (read: Read | null, ...path: Path) => {
      const found = read?.span(...path);
      if (!found) return;
      this.lit(MAP, found);
      this.panes.get(MAP)!.seen(found.from, Math.min(found.to, found.from + 12));
    };
    const over = (event: MouseEvent) => {
      if ("pointerType" in event && event.pointerType === "touch" && event.type === "pointerover" || this.bed.classList.contains("held") || this.fit.classList.contains("held") || this.held) return;
      const { target } = event;
      if (!(target instanceof Element)) return;
      const spot = target.closest<Spot>(".spot"), cable = target.closest<SVGElement>(".cable"), read = this.panes.has(MAP) ? map() : null;
      this.quiet();
      if (cable) {
        cable.classList.add("on");
        return show(read, ...this.pathOf(this.desk!.cables[+cable.dataset.cable!]));
      }
      if (!spot || !this.desk) return;
      if (spot.matches(".frame")) return show(read, ...this.groups.find(({ id }) => id === spot.dataset.id)!.path);
      const { id } = spot.dataset, { kind, path } = this.desk.node(id), part = target.closest<Control>("[data-at], [data-path]"), [own] = boundTo(part?.$part ?? {});
      const port = target.closest<Jack>(".jack")?.dataset, joined = port && this.desk.cables.find(({ from, to }) => same(port.side === "input" ? to : from, { node: id, port: port.port }));
      if (joined) show(read, ...this.pathOf(joined));
      else if (own && read?.span(...path!, "settings", own)) show(read, ...path!, "settings", own);
      else show(read, ...path!);
      const pane = this.panes.get(`nodes/${kind}.js`);
      if (!pane) return;
      pane.glass.classList.add("on");
      const lines = part && this.linesOf(part, id);
      if (!lines?.size) return;
      pane.light(lines);
      pane.seen(Math.min(...lines), Math.max(...lines));
    };
    this.fit.addEventListener("pointerover", over);
    this.fit.addEventListener("click", over);
    this.fit.addEventListener("pointerleave", () => { if (!this.held) this.quiet(); });
    const pane = this.panes.get(MAP);
    if (!pane) return;
    let was: number | undefined;
    const point = (event: MouseEvent) => {
      const { line } = pane.spot(event);
      if (line === was) return;
      was = line;
      this.quiet();
      const read = line ? map() : null;
      if (!read || line === undefined) return;
      const path = read.at(line);
      let deep = 0;
      while (path[deep] === "nodes" && deep + 1 < path.length) deep += 2;
      if (!deep || !this.desk) return;
      const id = path[deep - 1], [part, key] = path.slice(deep);
      if (typeof id !== "string") return;
      const group = this.groups.find(group => group.id === id);
      const card = (id: string) => this.cards.get(id)?.dom, jack = ({ node, port }: End, side: Side) => card(node)?.querySelector(`.jack[data-port="${CSS.escape(port)}"][data-side="${side}"]`);
      const plugs = part === "inputs" || part === "outputs", to = part === "outputs" ? id + "/out" : id;
      const cables = this.desk.cables.flatMap((cable, at) => plugs && cable.to.node === to && (key ?? cable.to.port) === cable.to.port ? [{ ...cable, at }] : []);
      const shown = part === "settings" && typeof key === "string" && key && [...card(id)?.querySelectorAll<Control>(".part") ?? []].find(({ $part }) => boundTo($part).includes(key));
      for (const { at } of cables) this.svg.querySelector(`[data-cable="${at}"]`)?.classList.add("on");
      this.haloed((cables.length ? cables.flatMap(({ from, to }) => [jack(from, "output"), jack(to, "input")]) : [shown || (group ? this.frames.get(id) : card(id))]).filter(item => !!item));
      this.lit(MAP, read.span(...path.slice(0, part ? deep + (key === undefined ? 1 : 2) : deep)));
    };
    pane.scroller.addEventListener("pointermove", event => { if (event.pointerType !== "touch" && !event.buttons) point(event); });
    pane.scroller.addEventListener("click", event => { if (thumb.matches) point(event); });
    pane.scroller.addEventListener("pointerleave", () => { was = undefined; this.quiet(); });
  }

  shape({ node, port }: End, side: Side) {
    const spec = this.desk!.interfaces[node];
    return side === "output" ? spec.outputs[port] : spec.inputs[port];
  }

  cabling() {
    const { bed } = this, portOf = ({ node, port }: End, side: Side) => this.desk!.layouts[node][side === "input" ? "inputs" : "outputs"].find(({ name }) => name === port)!;
    const place = (end: End, side: Side) => {
      const spot = portOf(end, side), [x, y] = this.places[end.node];
      return [x + spot.at[0], y + spot.at[1]];
    };
    const end = (jack: Jack) => ({ node: jack.closest<Spot>(".spot")!.dataset.id, port: jack.dataset.port });
    bed.addEventListener("pointerdown", async event => {
      if (!(event.target instanceof Element)) return;
      const jack = event.target.closest<Jack>(".jack"), { pointerId } = event;
      if (event.button || !jack || !this.desk || !this.camera || this.far || this.groups.length) return;
      event.preventDefault();
      try { jack.setPointerCapture(pointerId); } catch {}
      const { desk } = this, here = end(jack), input = jack.dataset.side === "input", pulled = input ? desk.cables.find(({ to }) => same(to, here)) : undefined;
      const from = pulled ? pulled.from : here, side = pulled || !input ? "output" : "input", other = side === "output" ? "input" : "output", start = place(from, side), cable = new Cable(this.front), old = desk.cables;
      this.held = true;
      if (pulled) {
        desk.cables = old.filter(cable => cable !== pulled);
        this.route();
        this.dirty = desk.whole = true;
      }
      const jacks = [...this.fit.querySelectorAll<Jack>(`.jack[data-side="${other}"]`)], answers = new Map<Jack, ReturnType<Calls["fit"]>>();
      for (const jack of jacks) {
        const to = end(jack), [given, wanted] = side === "output" ? [this.shape(from, "output"), this.shape(to, "input")] : [this.shape(to, "output"), this.shape(from, "input")], taker = side === "output" ? to : from;
        call("fit", { wanted, given, taker: desk.titles[taker.node], port: this.titleOf(taker) }).then(told => {
          answers.set(jack, told);
          if (this.held) jack.dataset.fits = told.fits ? "yes" : "no";
        }).catch(() => {});
      }
      let aim: Jack | undefined;
      const move = (event: PointerEvent) => {
        if (event.pointerId !== pointerId) return;
        const box = this.fit.getBoundingClientRect(), at = [(event.clientX - box.left) / this.scale, (event.clientY - box.top) / this.scale];
        const near = jacks.map(jack => [jack, Math.hypot(...place(end(jack), other).map((n, i) => n - at[i]))] as const).sort((a, b) => a[1] - b[1])[0];
        aim = near?.[1] < Math.max(34, (event.pointerType === "touch" ? 34 : 0) / this.scale) ? near[0] : undefined;
        const tip = aim ? place(end(aim), other) : at;
        const first = portOf(from, side).toward, last = aim?.dataset.toward;
        if (side === "output") cable.lay(start, tip, { outlet: first, inlet: last });
        else cable.lay(tip, start, { outlet: last, inlet: first });
        const why = aim && answers.get(aim)?.why;
        if (aim && aim !== this.aimed && why) this.say(aim, why);
        this.aimed = aim;
      };
      const over = async (event: PointerEvent) => {
        if (event.pointerId !== pointerId) return;
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", over);
        window.removeEventListener("pointercancel", over);
        cable.remove();
        this.held = false;
        for (const jack of jacks) delete jack.dataset.fits;
        const joined = aim && (side === "output" ? { from, to: end(aim) } : { from: end(aim), to: from }), rest = desk.cables.filter(({ to }) => !joined || !same(to, joined.to));
        await this.joined(joined ? [...rest, joined] : desk.cables, old, joined, aim ?? jack);
      };
      move(event);
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", over);
      window.addEventListener("pointercancel", over);
    });
  }

  titleOf({ node, port }: End) {
    const layout = this.desk!.layouts[node], at = layout.inputs.findIndex(({ name }) => name === port);
    return layout.legends.find(({ input, index }) => input && index === at)?.lines.join(" ") ?? port;
  }

  async joined(cables: Wire[], old: Wire[], joined: Wire|undefined, jack: Jack) {
    const desk = this.desk!;
    let why;
    desk.cables = cables;
    try {
      await desk.update(false);
      why = joined && desk.wrong[joined.to.node]?.[joined.to.port];
    } catch (error) { why = faultOf(error).message; }
    if (why) {
      desk.cables = old;
      await desk.update(false);
      this.say(jack, why);
    } else if (cables.length !== old.length || joined) {
      this.cables = cables;
      this.rewrite(joined && this.pathOf(joined));
    }
    this.dirty = desk.whole = desk.laid = true;
  }

  taken() {
    const { example } = this;
    kept(example.title, example.shelf ? this.shelf : {
      [MAP]: ask("write", { ...this.desk!.edits(), positions: this.sets.far })!,
      ...Object.fromEntries(Object.entries(example.files).map(([file, text]) => ["nodes/" + file, text])),
    });
  }
}

const LARGEST = 1.15, PANEL = "panel";
export class PanelFloor extends Bench {
  declare roof: HTMLElement;
  stand() {
    const { root } = this;
    [this.bed, this.fit] = [root.querySelector<HTMLElement>(".bed")!, root.querySelector<HTMLElement>(".fit")!];
    this.print = this.fit.innerHTML;
    this.roof = document.createElement("div");
    this.roof.className = "roof";
    const take = Object.assign(document.createElement("button"), { type: "button", className: "take", textContent: "Download project" });
    take.addEventListener("click", () => this.taken());
    this.roof.append(this.keyed(), take);
    root.prepend(this.roof);
    this.bed.after(this.faulty());
    this.pane = new Pane(root.querySelector<HTMLElement>(".glass")!, source => this.typed(source), () => this.typed(this.example.source ?? ""));
  }

  given(): Example {
    const { project } = projected({ ...this.example.shelf });
    return { ...project, panel: mapped(this.code).value, across: this.across };
  }
  async blamed({ line }: Fault) { return { line }; }

  get across() {
    const { paddingLeft, paddingRight } = getComputedStyle(this.bed);
    return Math.round(this.bed.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight));
  }
  get pieces() { return [...this.fit.querySelectorAll<HTMLElement>(".piece")]; }

  written() {
    this.pane.write(this.code, { title: PANEL, faults: this.lines, changed: this.edits.has(this.example.id) });
  }
  broken(fault: string, { line }: Place = {}) {
    this.stale = String(fault);
    this.lines = line ? { [line]: this.stale } : {};
    this.complain(this.stale, line && PANEL, line, this.pane);
    this.written();
  }

  typed(source: string) {
    if (source === this.example.source) this.edits.delete(this.example.id); else this.edits.set(this.example.id, source);
    this.written();
    clearTimeout(this.typing);
    this.typing = window.setTimeout(() => this.mounted(), 300);
  }
  async mounted() {
    const { desk } = this;
    if (!desk) return this.open(false);
    try {
      await desk.mount(mapped(this.code).value, this.across);
    } catch (error) { const fault = faultOf(error); return this.broken(fault.message, fault); }
    this.stale = false;
    this.lines = {};
    this.written();
    this.dirty = true;
  }

  paint() {
    const { desk } = this;
    if (!desk?.panelView) return;
    const paint = painter({ measure, parts: desk.parts, prints: desk.prints }), card = this.cards.get("") ?? this.cards.set("", {}).get("")!;
    const now = paint.panel(desk.panelView, desk);
    if (card.dom?.isConnected) card.dom = patch(card.dom, card.tree!, now);
    else this.fit.replaceChildren(card.dom = make(now));
    card.tree = now;
    const shape = JSON.stringify([desk.panelView.size, desk.panelView.pieces.map(({ node, key, made }) => [node, key, made?.size])]);
    if (card.shape !== shape) {
      card.shape = shape;
      this.fitted();
    }
    this.telling();
  }

  fitted() {
    const panel = this.fit.querySelector<HTMLElement>(".panel");
    if (!panel || !this.desk) return;
    if (this.desk.across !== this.across && this.across > 0) {
      this.desk.across = this.across;
      this.mounted();
    }
    this.scale = Math.min(LARGEST, this.across / panel.offsetWidth);
    this.fit.style.zoom = String(this.scale);
  }

  telling() {
    this.counted();
    const { desk } = this;
    if (!desk || this.stale) return;
    const broke = desk.ids.find(id => desk.errors[id] ?? desk.displays[id]?.error);
    this.complain(this.wrong ?? (broke ? `${desk.titles[broke!]}: ${desk.errors[broke] ?? desk.displays[broke].error}` : ""));
  }

  linked() {
    const { pane, fit } = this, read = () => { try { return mapped(this.code); } catch { return null; } };
    const quiet = () => {
      pane.light(new Set());
      this.haloed([]);
    };
    const lit = (read: Read, path: Path): [number, number] | undefined => {
      const found = read.span(...path);
      if (!found) return;
      const { from, to } = found;
      pane.light(new Set(Array.from({ length: to - from + 1 }, (_, i) => from + i)));
      return [from, to];
    };
    const places = (value: unknown): Path[] => Array.isArray(value) ? value.flatMap((item: unknown, zone) => {
      if (!item || typeof item !== "object" || !("controls" in item) || !item.controls) return [];
      return Object.keys(item.controls).map(name => [zone, "controls", name]);
    }) : [];
    const over = (event: MouseEvent) => {
      const { target, type } = event;
      if (!(target instanceof Element)) return;
      if ("pointerType" in event && event.pointerType === "touch" && type === "pointerover" || fit.classList.contains("held")) return;
      const piece = target.closest<HTMLElement>(".piece"), zone = target.closest<HTMLElement>(".zone"), told = read();
      quiet();
      if (!told || !piece && !zone) return;
      const seen = lit(told, piece ? places(told.value)[+piece.dataset.piece!] ?? [] : [+zone!.dataset.zone!, "name"]);
      if (seen) pane.seen(...seen);
    };
    fit.addEventListener("pointerover", over);
    fit.addEventListener("click", over);
    fit.addEventListener("pointerleave", quiet);
    let was: number | undefined;
    const point = (event: MouseEvent) => {
      const { line } = pane.spot(event);
      if (line === was) return;
      was = line;
      quiet();
      const told = line ? read() : null;
      if (!told || line === undefined) return;
      const path = told.at(line), [zone, list, at] = path;
      if (zone === undefined) return;
      const one = list === "controls" && at !== undefined, own = places(told.value).flatMap(([own, , name], place) => own === zone && (!one || name === at) ? [place] : []);
      this.haloed([...one || list === "controls" ? [] : fit.querySelectorAll(`.zone[data-zone="${zone}"]`), ...list === "name" || list === "title" ? [] : own.map(place => this.pieces[place]).filter(Boolean)]);
      lit(told, path.slice(0, one ? 3 : list ? 2 : 1));
    };
    pane.scroller.addEventListener("pointermove", event => { if (event.pointerType !== "touch" && !event.buttons) point(event); });
    pane.scroller.addEventListener("click", event => { if (thumb.matches) point(event); });
    pane.scroller.addEventListener("pointerleave", () => { was = undefined; quiet(); });
  }

  taken() {
    const { shelf, title } = this.example;
    const text = this.desk ? ask("write", { ...this.desk.edits(), panel: this.desk.panel }) : shelf?.[MAP];
    if (text == null) return;
    kept(title, { ...shelf, [MAP]: text });
  }
}

export function floors(byId: Map<string,Sample>) {
  const live = new Map<HTMLElement, Bench>(), near = new IntersectionObserver(seen => {
    for (const { target, isIntersecting } of seen) {
      if (!(target instanceof HTMLElement)) continue;
      if (isIntersecting && !live.has(target)) {
        const floor = new (target.dataset.role === "panel" ? PanelFloor : Floor)(target);
        live.set(target, floor);
        floor.load(byId.get(target.id)!);
      }
      live.get(target)?.shown(isIntersecting);
    }
  }, { rootMargin: "300px 0px" });
  for (const floor of document.querySelectorAll(".floor[id]")) near.observe(floor);
}
