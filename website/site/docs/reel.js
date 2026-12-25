import { Bench, key } from "./bench.js";
import { make, patch } from "./card.js";
import { Desk } from "./engine/desk.js";
import { call } from "./live.js";
import { reel, walked } from "./runs.js";

const PACE = 420, flat = rows => JSON.stringify(rows);

class Reel extends Bench {
  stand() {
    const { root } = this, keys = document.createElement("div");
    Object.assign(this, { bed: root.querySelector(".bed"), fit: root.querySelector(".fit"), strip: root.querySelector(".scroll") });
    keys.className = "keys";
    this.pause = key("play", "Run through all ticks", () => this.walk());
    this.tick = document.createElement("output");
    this.back = Object.assign(document.createElement("button"), { type: "button", className: "undo", textContent: "Undo my changes", hidden: true });
    this.back.addEventListener("click", () => {
      this.rows = structuredClone(this.example.rows);
      this.again(this.at);
    });
    keys.append(key("start", "To the first tick", () => this.go(0)), this.pause, key("step", "One tick on", () => this.go(this.at + 1)), this.tick, this.back);
    this.strip.before(keys);
  }
  linked() {
    const { strip } = this;
    const at = ({ clientX }) => {
      const cells = [...strip.querySelectorAll("thead td")], near = cells.findIndex(cell => clientX < cell.getBoundingClientRect().right);
      return near < 0 ? cells.length - 1 : near;
    };
    strip.addEventListener("pointerdown", event => {
      const cell = event.target.closest("td");
      if (!cell || event.button) return;
      this.rest();
      this.go(+cell.dataset.tick);
      if (event.target.closest("button, input") || event.pointerType === "touch" && !cell.closest("thead")) return;
      event.preventDefault();
      const move = event => this.go(at(event)), over = () => {
        removeEventListener("pointermove", move);
        for (const name of ["pointerup", "pointercancel"]) removeEventListener(name, over);
      };
      addEventListener("pointermove", move);
      for (const name of ["pointerup", "pointercancel"]) addEventListener(name, over);
    });
    strip.addEventListener("click", ({ target }) => {
      const cell = target.closest(".gets td"), button = target.closest("button");
      if (cell && button) this.change(cell, cell.parentElement.dataset.port, +cell.dataset.tick);
    });
  }
  telling() {}
  tied() {}
  pass() {
    const { desk } = this;
    if (!desk?.moving && !this.dirty || this.busy) return;
    this.busy = true;
    this.dirty = false;
    desk.play().then(() => { if (this.desk === desk) this.paint(); }).catch(() => {}).finally(() => { this.busy = false; });
  }

  async load(example) {
    this.example = example;
    this.rows = structuredClone(example.rows);
    this.count = Math.max(...Object.values(example.rows).map(row => row.length));
    await this.again(this.count - 1);
  }
  async again(at) {
    await this.open(true);
    if (this.desk) this.go(at, true);
  }
  async open() {
    const mine = this.turn = {}, { example } = this, desk = new Desk(call, { nodes: structuredClone(example.nodes), files: example.files });
    try {
      if (!await desk.open()) throw new Error(Object.values(desk.faults)[0]);
      const notes = await walked(call, desk, this.rows), old = this.notes;
      if (this.turn !== mine) return desk.close();
      const changed = new Set();
      if (old) for (const [i, note] of notes.entries()) for (const [port, value] of Object.entries(note.gave ?? {})) if (old[i]?.gave?.[port] !== value) changed.add(`gives ${port} ${i}`);
      this.desk?.close().catch(() => {});
      Object.assign(this, { desk, notes, fresh: changed, dead: false });
    } catch (error) {
      if (error.refused) return this.refused();
    }
    this.back.hidden = flat(this.rows) === flat(example.rows);
  }

  async go(at, sure) {
    at = Math.max(0, Math.min(this.count - 1, at));
    if (!this.notes || at === this.at && !sure) return;
    this.at = at;
    this.drawn();
    if (this.walking) return this.next = true;
    this.walking = true;
    do {
      this.next = false;
      const { desk } = this, last = this.at;
      await walked(call, desk, this.rows, last).catch(() => {});
      if (this.desk === desk && last === this.at) {
        this.clock = desk.time;
        this.paint();
      }
    } while (this.next);
    this.walking = false;
    this.shown(true);
  }
  drawn() {
    const tree = reel(this, this.notes, this.at, { live: true, fresh: this.fresh });
    if (this.tree) patch(this.strip.firstChild, this.tree, tree); else this.strip.replaceChildren(make(tree));
    this.tree = tree;
    this.tick.textContent = `Tick ${this.at}`;
  }

  rest() { clearInterval(this.pace); }
  walk() {
    this.rest();
    this.go(0);
    this.pace = setInterval(() => {
      if (this.at >= this.count - 1) return this.rest();
      this.go(this.at + 1);
    }, PACE);
  }

  change(cell, port, i) {
    const row = this.rows[port], now = row[i] ?? null;
    if (typeof (now ?? row.find(value => value !== null)) === "boolean") {
      row[i] = !now;
      return this.again(i);
    }
    const field = document.createElement("input");
    Object.assign(field, { value: now === null ? "" : typeof now === "string" ? now : JSON.stringify(now), spellcheck: false, autocomplete: "off" });
    field.setAttribute("aria-label", `${port} in tick ${i}. Leave it empty for null`);
    cell.append(field);
    field.focus({ preventScroll: true });
    field.select();
    let over = false;
    const done = keep => {
      if (over) return;
      over = true;
      const text = field.value.trim();
      field.remove();
      if (!keep) return;
      let value = text;
      try { value = JSON.parse(text); } catch { if (text === "" || text === "-") value = null; }
      if (JSON.stringify(value) === JSON.stringify(now)) return;
      row[i] = value;
      this.again(i);
    };
    field.addEventListener("blur", () => done(true));
    field.addEventListener("keydown", event => {
      event.stopPropagation();
      if (event.key === "Enter") done(true);
      if (event.key === "Escape") done(false);
    });
  }
}

export function reels(byId) {
  const live = new Map(), near = new IntersectionObserver(seen => {
    for (const { target, isIntersecting } of seen) {
      if (isIntersecting && !live.has(target)) {
        const made = new Reel(target);
        live.set(target, made);
        made.load(byId.get(target.id));
      }
      live.get(target)?.shown(isIntersecting);
    }
  }, { rootMargin: "200px 0px" });
  for (const root of document.querySelectorAll(".run[id]")) near.observe(root);
}
