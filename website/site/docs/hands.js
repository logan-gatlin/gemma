const FINER = [1, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01];
const clamp = (n, low, high) => Math.max(low, Math.min(high, n));
const fineness = (beyond, shift) => FINER[clamp(Math.floor(beyond / 40), 0, FINER.length - 1)] * (shift ? 0.1 : 1);
const beyond = (at, low, high) => Math.max(low - at, at - high);

class Pull {
  constructor() { Object.assign(this, { at: 0, way: 0, grain: 1 }); }
  to(at, fine) {
    this.way += fine * (at - this.at);
    this.at = at;
    this.grain = Math.min(this.grain, fine);
    return this.way;
  }
  get pixels() {
    const parts = Math.round(1 / this.grain);
    return Math.round(this.way * parts) / parts;
  }
}

const EDIT = "$gemma.edit";
export function hands(bench, root) {
  const elsewhere = new Set(["file", "folder", "target", "learn", "device", "channel"]);
  let busy = false, waiting = [];

  async function send(job) {
    const last = waiting.at(-1);
    if (last && job.moves && last.moves && last.key === job.key && !last.begin) waiting[waiting.length - 1] = job;
    else waiting.push(job);
    if (busy) return;
    busy = true;
    try {
      while (waiting.length) await waiting.shift().run();
    } catch (error) {
      bench.failed(error);
    }
    busy = false;
  }
  const act = (id, name, event, moves) => send({ key: id + name + event.binding + event.path, begin: event.begin, moves, run: () => bench.act(id, name, event) });
  const set = (id, key, value) => send({ key: id + key, run: () => bench.set(id, { [key]: value }) });
  const edit = (id, field, event, moves) => act(id, field.action ?? EDIT, { ...event, binding: field.binding, path: field.path ?? "", rules: field.rules }, moves);

  function drag(event, box, scale, move, over) {
    const { pointerId, target } = event;
    try { target.setPointerCapture(pointerId); } catch {}
    const moved = event => { if (event.pointerId === pointerId) move(event); };
    const up = event => {
      if (event.pointerId !== pointerId) return;
      for (const [name, tell] of [["pointermove", moved], ["pointerup", up], ["pointercancel", up]]) removeEventListener(name, tell);
      root.classList.remove("held");
      over?.(event);
    };
    for (const [name, tell] of [["pointermove", moved], ["pointerup", up], ["pointercancel", up]]) addEventListener(name, tell);
    root.classList.add("held");
  }

  function gripped(event, box, scale) {
    const start = [event.clientX, event.clientY], pulls = [new Pull(), new Pull()], from = [(start[0] - box.left) / scale, (start[1] - box.top) / scale], size = [box.width / scale, box.height / scale];
    let far = false;
    return (event, fine) => {
      const way = [event.clientX - start[0], event.clientY - start[1]];
      far ||= Math.hypot(...way) >= 3;
      const went = pulls.map((pull, i) => far ? pull.to(way[i], fine) / scale : (pull.to(way[i], fine), 0));
      return { went, at: from.map((from, i) => clamp(from + went[i], 0, size[i])), size };
    };
  }

  function action(id, { name, data = null }, gesture, event, box, scale, follows) {
    const grip = gripped(event, box, scale), frame = follows ? null : root.getBoundingClientRect();
    let begin = true;
    return event => {
      const off = frame ? Math.max(beyond(event.clientX, frame.left, frame.right), beyond(event.clientY, frame.top, frame.bottom)) : 0, fine = fineness(off, event.shiftKey);
      const { at: [x, y], went: [dx, dy] } = grip(event, fine);
      act(id, name, { x, y, dx, dy, zoom: scale, shift: event.shiftKey, fine, begin, gesture, data }, !begin);
      begin = false;
    };
  }

  function beside({ clientX, clientY, target }) {
    if (target.closest(".jack, textarea, input, button")) return null;
    const near = [...root.querySelectorAll(".part[data-live]")].map(part => {
      const box = part.getBoundingClientRect();
      return [part, Math.hypot(Math.max(0, beyond(clientX, box.left, box.right)), Math.max(0, beyond(clientY, box.top, box.bottom)))];
    }).sort((a, b) => a[1] - b[1])[0];
    return near?.[1] <= 13 ? near[0] : null;
  }

  function press(event) {
    if (event.button || !event.isPrimary || bench.far || event.target.closest("textarea, input")) return;
    let dom = event.target.closest(".part[data-live]") ?? (event.pointerType === "mouse" ? null : beside(event));
    if (!dom || !root.contains(dom)) return;
    event.preventDefault();
    document.activeElement?.closest?.(".entry")?.blur();
    if (event.pointerType !== "touch" || dom.dataset.free !== undefined) return engage(dom, event, "down");
    const { pointerId, clientX, clientY } = event, seen = event => {
      if (event.pointerId !== pointerId) return;
      const [x, y] = [Math.abs(event.clientX - clientX), Math.abs(event.clientY - clientY)], over = event.type !== "pointermove", tapped = event.type === "pointerup" && Math.max(x, y) < 10;
      if (!over && (x < 6 || x < y)) return;
      for (const name of ["pointermove", "pointerup", "pointercancel"]) removeEventListener(name, seen);
      if (!over || tapped) engage(dom, start, over ? "tap" : "pull");
    }, start = { pointerId, clientX, clientY, target: event.target, shiftKey: false };
    for (const name of ["pointermove", "pointerup", "pointercancel"]) addEventListener(name, seen);
  }

  function engage(dom, event, how) {
    const id = dom.$held.id, scale = bench.scale * (dom.$held.grown ?? 1), tap = how === "tap";
    bench.touched(dom);
    for (; dom && root.contains(dom); dom = dom.parentElement.closest(".part[data-live]")) {
      const { press, drag: pull, edit: field } = dom.$part, box = dom.getBoundingClientRect(), driven = dom.$held;
      if (press && how !== "pull") {
        const { type, binding, value } = press;
        if (type === "action") return action(id, press, "press", event, box, scale, true)(event);
        if (type === "set") return set(id, binding, value);
        if (type === "flip") return set(id, binding, !driven.values[binding]);
        if (type === "hold") {
          set(id, binding, true);
          if (tap) return setTimeout(() => set(id, binding, false), 160);
          return drag(event, box, scale, () => {}, () => set(id, binding, false));
        }
        if (type === "window") return bench.monitor(id, press);
        if (type === "remove") return bench.removed(id, press.input);
        if (elsewhere.has(type)) return bench.say(dom, "This opens only in Gemma.");
      }
      if (pull) {
        const { type, binding } = pull;
        if (type === "action") {
          const move = action(id, pull, "drag", event, box, scale, pull.follows);
          move(event);
          return tap || drag(event, box, scale, move);
        }
        if (type === "slide") {
          const grip = gripped(event, box, scale);
          let sent;
          const move = event => {
            const fine = fineness(beyond(event.clientY, box.top, box.bottom), event.shiftKey), { at: [x], size: [width] } = grip(event, fine), at = Math.min(1, x / width);
            if (at === sent) return;
            edit(id, pull, { gesture: "drag", begin: sent === undefined, at, fine }, sent !== undefined);
            sent = at;
          };
          move(event);
          return tap || drag(event, box, scale, move);
        }
        if (type === "scrub") {
          if (tap) return bench.say(dom, "Pull it to the side.");
          const start = [event.clientX, event.clientY], way = new Pull();
          let along, sent;
          return drag(event, box, scale, event => {
            const [x, y] = [event.clientX - start[0], event.clientY - start[1]];
            if (!along && Math.max(Math.abs(x), Math.abs(y)) < 3) return;
            along ??= Math.abs(x) > Math.abs(y) ? "x" : "y";
            const fine = fineness(along === "x" ? beyond(event.clientY, box.top, box.bottom) : beyond(event.clientX, box.left, box.right), event.shiftKey);
            way.to(along === "x" ? x : -y, fine);
            const pixels = 4 * way.pixels;
            if (pixels === sent) return;
            edit(id, pull, { gesture: "drag", begin: sent === undefined, pixels, fine }, sent !== undefined);
            sent = pixels;
          });
        }
        if (type === "flick") {
          if (tap) return set(id, binding, !driven.values[binding]);
          const from = event.clientY;
          let latched;
          const move = event => {
            const travel = event.clientY - from;
            if (Math.abs(travel) < clamp(box.height * 0.12, 3, 12)) return;
            const on = travel < 0;
            if (latched !== on) set(id, binding, latched = on);
          };
          return drag(event, box, scale, move, () => { if (latched === undefined) set(id, binding, !driven.values[binding]); });
        }
      }
      if (field) {
        if (tap || !field.rules && how === "down") return typing(dom, id, field);
        if (!field.rules) return;
        const from = event.clientX;
        let sent, clicked = true, start = 0, held, rules = field.rules;
        return drag(event, box, scale, event => {
          const raw = event.clientX - from, way = raw - clamp(raw, -3, 3), fine = fineness(beyond(event.clientY, box.top, box.bottom), event.shiftKey);
          if (clicked) {
            if (!way) return;
            [clicked, held] = [false, fine];
          }
          if (held !== fine) {
            [start, held] = [way, fine];
            if (sent !== undefined) rules = Object.fromEntries(Object.entries(rules).filter(([key]) => key !== "from"));
            sent = undefined;
          }
          const pixels = way - start;
          if (!pixels && sent === undefined || sent === pixels) return;
          edit(id, { ...field, rules }, { gesture: "drag", begin: sent === undefined, pixels, room: box.width, fine }, sent !== undefined);
          sent = pixels;
        }, () => { if (clicked) typing(dom, id, field); });
      }
    }
  }

  function typing(dom, id, field) {
    const box = dom.getBoundingClientRect(), whole = root.getBoundingClientRect(), look = getComputedStyle(dom), { scale } = bench, entry = document.createElement("input");
    Object.assign(entry, { className: "entry", value: field.text ?? "", spellcheck: false, type: "text", inputMode: field.rules ? "text" : "" });
    entry.setAttribute("aria-label", field.binding);
    entry.style.cssText = `left:${(box.left - whole.left) / scale}px;top:${(box.top - whole.top) / scale}px;width:${box.width / scale}px;height:${box.height / scale}px;font-size:${parseFloat(look.fontSize) * (dom.$held.grown ?? 1)}px;text-align:${field.rules ? "right" : "left"};padding:0 ${field.rules ? 10 : 9}px`;
    root.append(entry);
    entry.focus();
    entry.select();
    let over = false;
    const done = keep => {
      if (over) return;
      over = true;
      const { value } = entry;
      entry.remove();
      if (keep && value !== (field.text ?? "")) edit(id, field, { gesture: "type", begin: true, text: value });
    };
    entry.addEventListener("blur", () => done(true));
    entry.addEventListener("keydown", event => {
      event.stopPropagation();
      if (event.key === "Enter") done(true);
      if (event.key === "Escape") done(false);
    });
  }

  function page(event) {
    const dom = event.target.closest("[data-field]");
    if (!dom || bench.far || !root.contains(dom) || dom.querySelector("textarea")) return;
    const { $held: held } = dom.closest("[data-node]"), { id } = held, key = dom.dataset.field, paper = dom.querySelector(".sheet:not(.under)");
    if (held.locked({ edit: { binding: key } })) return;
    const pad = document.createElement("textarea");
    Object.assign(pad, { className: "entry pad", value: held.values[key] ?? "", spellcheck: false });
    pad.setAttribute("aria-label", key);
    paper.append(pad);
    pad.focus();
    const tell = () => set(id, key, pad.value);
    pad.addEventListener("input", tell);
    pad.addEventListener("keydown", event => { event.stopPropagation(); if (event.key === "Escape") pad.blur(); });
    pad.addEventListener("blur", () => pad.remove());
  }

  root.addEventListener("pointerdown", press);
  root.addEventListener("click", page);
}
