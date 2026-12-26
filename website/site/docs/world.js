import { Bench, key, measure, where } from "./bench.js";
import { Cable, lead } from "./cables.js";
import { ask, ready } from "./gemma.js";
import { boundTo, html, make, painter, patch } from "./card.js";
import { fresh } from "./code.js";
import { arranged, cabled, frame, landing, NARROW, nested, stacked } from "./floor.js";
import { mapped } from "./json.js";
import { groupOf } from "./engine/desk.js";
import { folded, named, opened, written } from "./engine/sheet.js";
import { call } from "./live.js";
import { Pane, saved, slim, still, thumb } from "./pane.js";
import { running } from "./runs.js";
import { zip } from "./zip.js";

const MAP = "workspace.json", clamp = (n, low, high) => Math.max(low, Math.min(high, n));
const projected = shelf => {
  let read;
  try { read = mapped(shelf[MAP]); } catch (error) { throw Object.assign(error, { file: MAP }); }
  const { positions, ...project } = opened(read.value);
  return { positions, project: { ...project, files: running(shelf) } };
};
const kept = (title, files) => {
  const name = title.replace(/\s+/g, "-");
  saved(name + ".zip", zip(Object.fromEntries(Object.entries(files).map(([file, text]) => [`${name}/${file}`, text]))));
};
const same = (a, b) => a.node === b.node && a.port === b.port;
const reached = (whole, path) => path.reduce((value, key) => value[key], whole);

export class Floor extends Bench {
  stand() {
    const { root } = this;
    Object.assign(this, { bed: root.querySelector(".canvas"), fit: root.querySelector(".world"), panes: new Map(), sets: { far: {}, close: {} }, rails: { far: {}, close: {} }, frames: new Map(), groups: [], over: false, wires: {}, spotOf: new Map(), homes: new Map(), camera: null });
    this.ropes = Object.fromEntries(["far", "close"].map(look => [look, this.fit.querySelector(".cables." + look)]));
    this.front = this.svg.cloneNode();
    this.front.setAttribute("class", "cables front");
    this.fit.append(this.front);
    this.roof = document.createElement("div");
    this.roof.className = "roof";
    const keys = this.keyed(), sizes = Object.assign(document.createElement("div"), { className: "keys sizes" }), zoom = by => () => this.zoomed(this.scale * by);
    this.whole = key("all", "Show all", () => this.turned(slim.matches && !this.over));
    sizes.append(key("less", "Smaller", zoom(1 / 1.35)), key("more", "Larger", zoom(1.35)), this.whole);
    const take = Object.assign(document.createElement("button"), { type: "button", className: "take", textContent: "Download project" });
    take.addEventListener("click", () => this.taken());
    this.roof.append(keys, sizes, take);
    root.prepend(this.roof);
    this.bed.after(this.faulty());
    this.fault.classList.add("told");
    for (const glass of root.querySelectorAll(".glass[data-file]")) {
      const { file } = glass.dataset;
      this.panes.set(file, new Pane(glass, source => this.typed(source, file), () => this.typed(this.example.shelf[file], file)));
    }
    slim.addEventListener("change", () => this.turned(false));
    this.panned();
    this.cabling();
  }

  get look() { return slim.matches && !this.over ? "close" : "far"; }
  get places() { return this.sets[this.look]; }
  get svg() { return this.ropes[this.look]; }

  spots(id) { return this.spotOf.get(id); }

  async load(example) {
    this.example = example;
    this.shelf = { ...example.shelf };
    this.lines = {};
    this.clock = example.time;
    this.groups = example.groups ?? [];
    for (const spot of this.fit.querySelectorAll(".spot")) {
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

  sizeOf(id) {
    const { offsetWidth, offsetHeight } = this.spotOf.get(id) ?? {};
    return this.rails[this.look][id]?.size ?? this.desk?.layouts[id]?.size ?? [offsetWidth || 300, offsetHeight || 160];
  }
  get layouts() { return { ...this.desk.layouts, ...this.rails[this.look] }; }
  terminals = (group, window) => ask("terminals", this.desk.interfaces[group.id], group.name, window);
  packed(cables, ids = [...this.spotOf.keys()], pack = nested(stacked, ids, cables, Object.fromEntries(ids.map(id => [id, this.sizeOf(id)])), this.groups, this.terminals)) {
    this.pack = pack;
    this.sets.close = this.pack.places;
    this.rails.close = this.pack.layouts;
  }

  given() {
    const { example } = this;
    if (!example.shelf) return { nodes: example.nodes.map(node => ({ ...node, values: this.kept?.[node.id] ?? node.values })), cables: this.cables ?? example.cables, files: example.files };
    const { positions, project } = projected(this.shelf);
    this.asked = positions;
    return project;
  }

  async blamed(fault, desk) {
    if (fault.file) return { file: fault.file, line: fault.line };
    const kind = Object.keys(desk?.faults ?? {})[0], file = `nodes/${kind}.js`;
    if (!this.shelf[file]) return {};
    return { file, line: /\.js:(\d+)/.exec(desk.faults[kind])?.[1] ?? await where(this.shelf[file]).catch(() => undefined) };
  }

  placed() {
    const { desk } = this, { ids, groups } = desk, asked = groups.length ? {} : this.asked ?? {}, known = ids.filter(id => asked[id] && !this.spotOf.get(id)?.classList.contains("afloat"));
    this.groups = groups;
    if (known.length) {
      const least = [0, 1].map(way => Math.min(...known.map(id => asked[id][way])));
      this.origin ??= least;
      for (const id of known) this.sets.far[id] = asked[id].map((n, way) => n - this.origin[way]);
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
      const spot = this.spotOf.get(id), { far, close } = this.sets;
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
      const dom = this.frames.get(id), { far, close } = this.sets, values = [...far[id], ...close[id], ...this.rails.far[id].size, ...this.rails.close[id].size];
      dom.dataset.id = id;
      for (const [i, name] of ["x", "y", "a", "b", "w", "h", "c", "e"].entries()) dom.style.setProperty("--" + name, values[i] + "px");
      if (!dom.isConnected) this.fit.prepend(dom);
    }
  }

  paint() {
    if (this.desk.laid) {
      this.desk.laid = false;
      this.placed();
      this.route();
      this.fitted();
    }
    super.paint();
  }

  route() {
    const { desk } = this, { wires, cables } = cabled(lead, desk.cables, this.places, this.layouts);
    this.wires = wires;
    for (const group of this.groups) this.frames.get(group.id).innerHTML = html(frame(group, this.layouts, wires));
    this.svg.replaceChildren(...cables.map(make));
  }

  extent() {
    const boxes = [...this.spotOf.keys(), ...this.frames.keys()].map(id => [...this.places[id], ...this.places[id].map((n, i) => n + this.sizeOf(id)[i])]), edge = (i, pick) => pick(...boxes.map(box => box[i]));
    return [edge(0, Math.min), edge(1, Math.min), edge(2, Math.max), edge(3, Math.max)];
  }

  fitted() {
    if (!this.spotOf?.size) return;
    const { bed } = this, wide = bed.clientWidth;
    if (!this.camera) {
      this.engaged(this.strayed = false);
      if (this.look === "close") {
        const { first, size: [, tall], columns } = this.pack, next = columns.length > 1 ? NARROW.next : 0;
        this.scale = Math.min(1, (wide - 2 * NARROW.edge - next) / first);
        bed.style.height = Math.round(tall * this.scale + 2 * NARROW.roof) + "px";
        this.camera = { x: (wide - next - first * this.scale) / 2, y: NARROW.roof };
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
  engaged(on) {
    this.near = on;
    this.bed.classList.toggle("near", on);
  }
  turned(over) {
    this.over = over;
    this.camera = null;
    this.bed.classList.toggle("entire", over);
    this.whole.setAttribute("aria-pressed", over);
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
    this.glide = setTimeout(() => this.fit.classList.remove("gliding"), 320);
  }
  stops() {
    const wide = this.bed.clientWidth, { scale, pack: { columns } } = this;
    if (columns.length < 2) return [this.camera.x];
    const last = columns.at(-1), end = wide - NARROW.edge - scale * (last.x + last.wide), found = columns.flatMap(({ x, wide: w }) => [NARROW.edge - scale * x, ...scale * w > wide - 2 * NARROW.edge ? [wide - NARROW.edge - scale * (x + w)] : []]);
    return [...found.filter(at => at > end), end];
  }
  landed(speed) {
    const stops = this.stops(), aim = this.camera.x + clamp(speed * 260, -this.bed.clientWidth, this.bed.clientWidth);
    this.camera.x = stops.toSorted((a, b) => Math.abs(a - aim) - Math.abs(b - aim))[0];
    this.gliding();
    this.looked();
  }
  visit(id) {
    if (slim.matches) {
      this.turned(false);
      const outer = id => this.pack.columns.find(({ ids }) => ids.includes(id)) ?? outer(this.groups.find(({ members }) => members.includes(id)).id);
      const { x } = outer(id), stops = this.stops(), aim = NARROW.edge - this.scale * x;
      this.camera.x = stops.toSorted((a, b) => Math.abs(a - aim) - Math.abs(b - aim))[0];
      return this.looked();
    }
    const [x, y] = this.places[id], [w, h] = this.sizeOf(id), { clientWidth: wide, clientHeight: high } = this.bed;
    this.scale = clamp(Math.min((wide - 32) / w, (high - 28) / h), 0.5, 1);
    this.camera = { x: (wide - this.scale * w) / 2 - this.scale * x, y: Math.max(14, (high - this.scale * h) / 2) - this.scale * y };
    this.engaged(true);
    this.gliding();
    this.looked();
  }
  shown(visible) {
    super.shown(visible);
    if (!visible && this.near) this.turned(this.over);
  }
  looked() {
    this.fit.style.transform = `translate(${this.camera.x}px,${this.camera.y}px) scale(${this.scale})`;
  }
  zoomed(zoom, at = [this.bed.clientWidth / 2, this.bed.clientHeight / 2]) {
    const next = clamp(zoom, 0.1, 1.6), { x, y } = this.camera;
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
    let two;
    const span = ({ touches: [a, b] }) => {
      const box = bed.getBoundingClientRect();
      return { far: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), at: [(a.clientX + b.clientX) / 2 - box.left, (a.clientY + b.clientY) / 2 - box.top] };
    };
    bed.addEventListener("touchstart", event => { two = event.touches.length === 2 && this.camera ? span(event) : undefined; }, { passive: true });
    bed.addEventListener("touchend", () => { two = undefined; }, { passive: true });
    bed.addEventListener("touchmove", event => {
      if (!two || event.touches.length !== 2) return;
      event.preventDefault();
      const now = span(event);
      this.camera = { x: this.camera.x + now.at[0] - two.at[0], y: this.camera.y + now.at[1] - two.at[1] };
      this.zoomed(this.scale * now.far / two.far, now.at);
      two = now;
    }, { passive: false });
    bed.addEventListener("click", ({ target }) => {
      const spot = this.far && target.closest(".spot");
      if (spot) this.visit(spot.dataset.id);
    });
    bed.addEventListener("pointerdown", event => {
      const { target, pointerId, clientX, clientY, pointerType } = event;
      if (event.button || event.defaultPrevented || !this.camera || !this.far && target.closest("textarea, input, .jack, .part[data-live], [data-field]")) return;
      const node = pointerType === "mouse" && this.look === "far" && !this.over && !this.groups.length && target.closest(".spot"), from = node ? [...this.places[node.dataset.id]] : [this.camera.x, this.camera.y], snaps = this.look === "close" && !this.near, stops = snaps && this.stops();
      const home = node && (this.homes.get(node.dataset.id) ?? from);
      if (node) this.homes.delete(node.dataset.id);
      let was = [event.timeStamp, clientX], speed = 0;
      if (pointerType === "mouse") event.preventDefault();
      const move = event => {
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
          this.camera = snaps ? { x: clamp(x, Math.min(...stops) - 44, Math.max(...stops) + 44), y: this.camera.y } : { x, y: pointerType === "mouse" || this.near ? from[1] + way[1] : this.camera.y };
          this.strayed = true;
          this.looked();
        }
      };
      const over = event => {
        if (event.type === "keydown" ? event.key !== "Escape" || !node : event.pointerId !== pointerId) return;
        bed.classList.remove("held");
        for (const [name, tell] of told) removeEventListener(name, tell);
        const lifted = node && node.classList.contains("lifted");
        if (lifted || node && home !== from) this.settled(node.dataset.id, home, lifted && event.type === "pointerup");
        if (snaps && this.camera.x !== from[0]) this.landed(event.timeStamp - was[0] > 80 ? 0 : speed);
      };
      const told = [["pointermove", move], ["pointerup", over], ["pointercancel", over], ["keydown", over]];
      for (const [name, tell] of told) addEventListener(name, tell);
    });
  }

  moved(id, place) {
    if (!this.desk) return;
    this.sets.far[id] = place;
    const spot = this.spotOf.get(id);
    for (const [i, name] of ["--x", "--y"].entries()) spot.style.setProperty(name, place[i] + "px");
    this.route();
    this.dirty = this.desk.whole = true;
  }

  settled(id, home, dropped) {
    if (!this.desk) return;
    const { homes, places } = this, spot = this.spotOf.get(id), from = places[id], others = [...this.spotOf.keys()].filter(other => other !== id);
    const place = dropped ? landing(home, this.sizeOf(id), from, others.map(other => [...homes.get(other) ?? places[other], ...this.sizeOf(other)])) : home;
    const start = performance.now(), span = still.matches ? 0 : 300;
    homes.set(id, place);
    spot.classList.remove("lifted");
    const glide = now => {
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
    this.asked = { ...this.asked, [id]: place.map((n, way) => n + this.origin[way]) };
    const { path } = this.desk.node(id);
    this.rewrite(whole => { reached(whole, path).at = this.asked[id]; }, () => [...path, "at"]);
  }

  rewrite(change, path) {
    if (!this.example.shelf) return;
    let read;
    try { read = mapped(this.shelf[MAP]); } catch { return; }
    change(read.value);
    this.shelf[MAP] = written(read.value);
    this.written();
    const { span } = mapped(this.shelf[MAP]), found = path && span(...path());
    if (found) {
      this.lit(MAP, found);
      this.panes.get(MAP)?.seen(found.from, found.to, false);
    }
  }

  async set(id, changed) {
    if (!await super.set(id, changed)) return;
    const { config, path } = this.desk.node(id);
    if (!this.example.shelf) (this.kept ??= {})[id] = { ...config };
    this.rewrite(whole => { reached(whole, path).settings = config; }, () => [...path, "settings", Object.keys(changed)[0]]);
  }

  written() {
    for (const [file, pane] of this.panes) {
      const old = this.example.shelf[file], now = this.shelf[file], changed = now !== old;
      pane.write(now, { title: file, fresh: changed ? fresh(old, now) : undefined, faults: this.lines[file], changed, plain: !file.endsWith(".js") });
    }
  }

  typed(source, file) {
    this.shelf[file] = source;
    this.written();
    clearTimeout(this.typing);
    this.typing = setTimeout(() => this.open(true), 300);
  }

  telling() {
    this.counted();
    const { desk } = this;
    if (!desk || this.stale) return;
    const wrong = Object.values(desk.wrong).flatMap(ports => Object.values(ports))[0], broke = desk.ids.find(id => desk.errors[id] ?? desk.displays[id]?.error), said = broke && (desk.errors[broke] ?? desk.displays[broke].error);
    const text = this.wrong ?? wrong ?? (said ? `${desk.titles[broke]}: ${said}` : ""), kind = broke && desk.node(broke).kind, line = desk.notes[kind]?.fell?.[0], lines = said && line && this.panes.has(`nodes/${kind}.js`) ? { [`nodes/${kind}.js`]: { [line]: said } } : {};
    this.complain(text, said && line && `nodes/${kind}.js`, line, this.panes.get(`nodes/${kind}.js`));
    if (JSON.stringify(lines) !== JSON.stringify(this.lines)) {
      this.lines = lines;
      this.written();
    }
  }

  broken(fault, { file, line } = {}) {
    this.stale = String(fault).split("\n    at ")[0].replace(/^SyntaxError: /, "");
    this.staleKind = /^nodes\/(.+)\.js$/.exec(file ?? "")?.[1];
    this.lines = file && line ? { [file]: { [line]: this.stale } } : {};
    this.complain(this.stale, file, line, this.panes.get(file));
    this.written();
    super.paint();
  }
  staleOf(id) { return !!this.stale && this.desk.node(id).kind === this.staleKind; }

  lit(file, { from, to } = { from: 1, to: 0 }) {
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

  pathOf({ to: { node, port } }) {
    const [id, leaving] = node.split("/"), { path } = this.desk.node(id) ?? this.groups.find(group => group.id === id);
    return [...path, leaving ? "outputs" : "inputs", port];
  }

  linked() {
    const map = () => { try { return mapped(this.shelf[MAP]); } catch { return null; } };
    const show = (read, ...path) => {
      const found = read?.span(...path);
      if (!found) return;
      this.lit(MAP, found);
      this.panes.get(MAP).seen(found.from, Math.min(found.to, found.from + 12));
    };
    const over = event => {
      if (event.pointerType === "touch" && event.type === "pointerover" || this.bed.classList.contains("held") || this.fit.classList.contains("held") || this.held) return;
      const { target } = event, spot = target.closest(".spot"), cable = target.closest(".cable"), read = this.panes.has(MAP) ? map() : null;
      this.quiet();
      if (cable) {
        cable.classList.add("on");
        return show(read, ...this.pathOf(this.desk.cables[+cable.dataset.cable]));
      }
      if (!spot || !this.desk) return;
      if (spot.matches(".frame")) return show(read, ...this.groups.find(({ id }) => id === spot.dataset.id).path);
      const { id } = spot.dataset, { kind, path } = this.desk.node(id), part = target.closest("[data-at], [data-path]"), [own] = boundTo(part?.$part ?? {});
      const port = target.closest(".jack")?.dataset, joined = port && this.desk.cables.find(({ from, to }) => same(port.side === "input" ? to : from, { node: id, port: port.port }));
      if (joined) show(read, ...this.pathOf(joined));
      else if (own && read?.span(...path, "settings", own)) show(read, ...path, "settings", own);
      else show(read, ...path);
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
    let was;
    const point = event => {
      const { line } = pane.spot(event);
      if (line === was) return;
      was = line;
      this.quiet();
      const read = line && map(), path = read?.at(line) ?? [];
      let deep = 0;
      while (path[deep] === "nodes" && deep + 1 < path.length) deep += 2;
      if (!deep || !this.desk) return;
      const id = path[deep - 1], [part, key] = path.slice(deep), group = this.groups.find(group => group.id === id);
      const card = id => this.cards.get(id)?.dom, jack = ({ node, port }, side) => card(node)?.querySelector(`.jack[data-port="${CSS.escape(port)}"][data-side="${side}"]`);
      const plugs = part === "inputs" || part === "outputs", to = part === "outputs" ? id + "/out" : id;
      const cables = this.desk.cables.flatMap((cable, at) => plugs && cable.to.node === to && (key ?? cable.to.port) === cable.to.port ? [{ ...cable, at }] : []);
      const shown = part === "settings" && key && [...card(id)?.querySelectorAll(".part") ?? []].find(({ $part }) => boundTo($part).includes(key));
      for (const { at } of cables) this.svg.querySelector(`[data-cable="${at}"]`)?.classList.add("on");
      this.haloed((cables.length ? cables.flatMap(({ from, to }) => [jack(from, "output"), jack(to, "input")]) : [shown || (group ? this.frames.get(id) : card(id))]).filter(Boolean));
      this.lit(MAP, read.span(...path.slice(0, part ? deep + (key === undefined ? 1 : 2) : deep)));
    };
    pane.scroller.addEventListener("pointermove", event => { if (event.pointerType !== "touch" && !event.buttons) point(event); });
    pane.scroller.addEventListener("click", event => { if (thumb.matches) point(event); });
    pane.scroller.addEventListener("pointerleave", () => { was = undefined; this.quiet(); });
  }

  shape({ node, port }, side) {
    const spec = this.desk.interfaces[node];
    return side === "output" ? spec.outputs[port] : spec.inputs[port] ?? groupOf(spec.groups, port)?.shape;
  }

  cabling() {
    const { bed } = this, portOf = ({ node, port }, side) => this.desk.layouts[node][side + "s"].find(({ name }) => name === port);
    const place = (end, side) => {
      const spot = portOf(end, side), [x, y] = this.places[end.node];
      return [x + spot.at[0], y + spot.at[1]];
    };
    const end = jack => jack && { node: jack.closest(".spot").dataset.id, port: jack.dataset.port };
    bed.addEventListener("pointerdown", async event => {
      const jack = event.target.closest(".jack"), { pointerId } = event;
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
      const jacks = [...this.fit.querySelectorAll(`.jack[data-side="${other}"]`)], answers = new Map();
      for (const jack of jacks) {
        const to = end(jack), [given, wanted] = side === "output" ? [this.shape(from, "output"), this.shape(to, "input")] : [this.shape(to, "output"), this.shape(from, "input")], taker = side === "output" ? to : from;
        call("fit", { wanted, given, taker: desk.titles[taker.node], port: this.titleOf(taker) }).then(told => {
          answers.set(jack, told);
          if (this.held) jack.dataset.fits = told.fits ? "yes" : "no";
        }).catch(() => {});
      }
      let aim;
      const move = event => {
        if (event.pointerId !== pointerId) return;
        const box = this.fit.getBoundingClientRect(), at = [(event.clientX - box.left) / this.scale, (event.clientY - box.top) / this.scale];
        const near = jacks.map(jack => [jack, Math.hypot(...place(end(jack), other).map((n, i) => n - at[i]))]).sort((a, b) => a[1] - b[1])[0];
        aim = near?.[1] < Math.max(34, (event.pointerType === "touch" ? 34 : 0) / this.scale) ? near[0] : undefined;
        const tip = aim ? place(end(aim), other) : at;
        const first = portOf(from, side).toward, last = aim?.dataset.toward;
        if (side === "output") cable.lay(start, tip, { outlet: first, inlet: last });
        else cable.lay(tip, start, { outlet: last, inlet: first });
        if (aim && aim !== this.told && answers.get(aim)?.why) this.say(aim, answers.get(aim).why);
        this.told = aim;
      };
      const over = async event => {
        if (event.pointerId !== pointerId) return;
        for (const [name, tell] of [["pointermove", move], ["pointerup", over], ["pointercancel", over]]) removeEventListener(name, tell);
        cable.remove();
        this.held = false;
        for (const jack of jacks) delete jack.dataset.fits;
        const joined = aim && (side === "output" ? { from, to: end(aim) } : { from: end(aim), to: from }), rest = desk.cables.filter(({ to }) => !joined || !same(to, joined.to));
        await this.joined(joined ? [...rest, joined] : desk.cables, old, joined, aim ?? jack);
      };
      move(event);
      for (const [name, tell] of [["pointermove", move], ["pointerup", over], ["pointercancel", over]]) addEventListener(name, tell);
    });
  }

  titleOf({ node, port }) {
    const layout = this.desk.layouts[node], at = layout.inputs.findIndex(({ name }) => name === port);
    return layout.legends.find(({ input, index }) => input && index === at)?.lines.join(" ") ?? port;
  }

  async joined(cables, old, joined, jack) {
    const { desk } = this;
    let why;
    desk.cables = cables;
    try {
      await desk.update(false);
      why = joined && desk.wrong[joined.to.node]?.[joined.to.port];
    } catch (error) { why = error.message; }
    if (why) {
      desk.cables = old;
      await desk.update(false);
      this.say(jack, why);
    } else if (cables.length !== old.length || joined) {
      this.cables = cables;
      this.rewrite(whole => {
        for (const cable of old) if (!cables.includes(cable)) delete reached(whole, this.pathOf(cable).slice(0, -1))[cable.to.port];
        if (joined) (reached(whole, desk.node(joined.to.node).path).inputs ??= {})[joined.to.port] = named(joined);
      }, joined && (() => this.pathOf(joined)));
    }
    this.dirty = desk.whole = desk.laid = true;
  }

  taken() {
    const { example } = this;
    kept(example.title, example.shelf ? this.shelf : {
      [MAP]: written(folded({ nodes: this.desk.nodes.map(node => ({ ...node, at: this.sets.far[node.id] })), cables: this.desk.cables })),
      ...Object.fromEntries(Object.entries(example.files).map(([file, text]) => ["nodes/" + file, text])),
    });
  }
}

const LARGEST = 1.15, PANEL = "panel";
export class PanelFloor extends Bench {
  stand() {
    const { root } = this;
    [this.bed, this.fit] = [root.querySelector(".bed"), root.querySelector(".fit")];
    this.print = this.fit.innerHTML;
    this.roof = document.createElement("div");
    this.roof.className = "roof";
    const take = Object.assign(document.createElement("button"), { type: "button", className: "take", textContent: "Download project" });
    take.addEventListener("click", () => this.taken());
    this.roof.append(this.keyed(), take);
    root.prepend(this.roof);
    this.bed.after(this.faulty());
    this.pane = new Pane(root.querySelector(".glass"), source => this.typed(source), () => this.typed(this.example.source));
  }

  given() {
    const { project } = projected({ ...this.example.shelf });
    return { ...project, panel: mapped(this.code).value, across: this.across };
  }
  async blamed({ line }) { return { line }; }

  get across() {
    const { paddingLeft, paddingRight } = getComputedStyle(this.bed);
    return Math.round(this.bed.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight));
  }
  get pieces() { return [...this.fit.querySelectorAll(".piece")]; }

  written() {
    this.pane.write(this.code, { title: PANEL, faults: this.lines, changed: this.edits.has(this.example.id), plain: true });
  }
  broken(fault, { line } = {}) {
    this.stale = String(fault);
    this.lines = line ? { [line]: this.stale } : {};
    this.complain(this.stale, line && PANEL, line, this.pane);
    this.written();
  }

  typed(source) {
    if (source === this.example.source) this.edits.delete(this.example.id); else this.edits.set(this.example.id, source);
    this.written();
    clearTimeout(this.typing);
    this.typing = setTimeout(() => this.mounted(), 300);
  }
  async mounted() {
    const { desk } = this;
    if (!desk) return this.open(false);
    try {
      await desk.mount(mapped(this.code).value, this.across);
    } catch (error) { return this.broken(error.message, error); }
    this.stale = false;
    this.lines = {};
    this.written();
    this.dirty = true;
  }

  paint() {
    const { desk } = this;
    if (!desk?.panelView) return;
    const paint = painter({ measure, parts: desk.parts, prints: desk.prints, stretched: this.stretched }), card = this.cards.get("") ?? this.cards.set("", {}).get("");
    const draw = () => {
      const now = paint.panel(desk.panelView, desk);
      if (card.dom?.isConnected) card.dom = patch(card.dom, card.tree, now);
      else this.fit.replaceChildren(card.dom = make(now));
      card.tree = now;
    };
    draw();
    const shape = JSON.stringify([desk.panelView.size, desk.panelView.pieces.map(({ node, key, made }) => [node, key, made?.size])]);
    if (card.shape !== shape) {
      card.shape = shape;
      if (this.pieces.map(dom => this.spread(dom.dataset.node, { dom })).some(Boolean)) draw();
      this.fitted();
    }
    this.telling();
  }

  fitted() {
    const panel = this.fit.querySelector(".panel");
    if (!panel || !this.desk) return;
    if (this.desk.across !== this.across && this.across > 0) {
      this.desk.across = this.across;
      this.mounted();
    }
    this.scale = Math.min(LARGEST, this.across / panel.offsetWidth);
    this.fit.style.zoom = this.scale;
  }

  telling() {
    this.counted();
    const { desk } = this;
    if (!desk || this.stale) return;
    const broke = desk.ids.find(id => desk.errors[id] ?? desk.displays[id]?.error);
    this.complain(this.wrong ?? (broke ? `${desk.titles[broke]}: ${desk.errors[broke] ?? desk.displays[broke].error}` : ""));
  }

  linked() {
    const { pane, fit } = this, read = () => { try { return mapped(this.code); } catch { return null; } };
    const quiet = () => {
      pane.light(new Set());
      this.haloed([]);
    };
    const lit = (read, path) => {
      const { from, to } = read?.span(...path) ?? {};
      if (!from) return;
      pane.light(new Set(Array.from({ length: to - from + 1 }, (_, i) => from + i)));
      return [from, to];
    };
    const places = value => value.flatMap(({ controls = {} }, zone) => Object.keys(controls).map(name => [zone, "controls", name]));
    const over = ({ target, pointerType, type }) => {
      if (pointerType === "touch" && type === "pointerover" || fit.classList.contains("held")) return;
      const piece = target.closest(".piece"), zone = target.closest(".zone"), told = read();
      quiet();
      if (!told || !piece && !zone) return;
      const seen = lit(told, piece ? places(told.value)[piece.dataset.piece] ?? [] : [+zone.dataset.zone, "name"]);
      if (seen) pane.seen(...seen);
    };
    fit.addEventListener("pointerover", over);
    fit.addEventListener("click", over);
    fit.addEventListener("pointerleave", quiet);
    let was;
    const point = event => {
      const { line } = pane.spot(event);
      if (line === was) return;
      was = line;
      quiet();
      const told = line && read(), path = told?.at(line) ?? [], [zone, list, at] = path;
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
    const { shelf, title } = this.example, { value } = mapped(shelf[MAP]);
    for (const { path, config } of this.desk?.nodes ?? []) if (Object.keys(config).length) reached(value, path).settings = config;
    try { value.panel = mapped(this.code).value; } catch {}
    kept(title, { ...shelf, [MAP]: written(value) });
  }
}

export function floors(byId) {
  const live = new Map(), near = new IntersectionObserver(seen => {
    for (const { target, isIntersecting } of seen) {
      if (isIntersecting && !live.has(target)) {
        const floor = new (target.dataset.role === "panel" ? PanelFloor : Floor)(target);
        live.set(target, floor);
        floor.load(byId.get(target.id));
      }
      live.get(target)?.shown(isIntersecting);
    }
  }, { rootMargin: "300px 0px" });
  for (const floor of document.querySelectorAll(".floor[id]")) near.observe(floor);
}
