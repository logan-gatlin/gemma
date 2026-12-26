import { ask, ready } from "./gemma.js";

const beyond = (at, low, high) => Math.max(0, low - at, at - high);
const EDIT = "$gemma.edit";
export function hands(bench, root) {
  const elsewhere = new Set(["file", "folder", "target", "learn", "device", "channel", "open"]);
  let busy = false, waiting = [];

  async function send(job) {
    const last = waiting.at(-1);
    if (last && job.moves && last.moves && last.key === job.key) waiting[waiting.length - 1] = job;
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
  const act = (id, name, event) => send({ key: id + name + event.binding + event.path, moves: !event.begin, run: () => bench.act(id, name, event) });
  const set = (id, key, value) => send({ key: id + key, run: () => bench.set(id, { [key]: value }) });
  const edit = (id, field, event) => act(id, field.action ?? EDIT, { ...event, binding: field.binding, path: field.path ?? "", rules: field.rules });

  const area = ({ left, top, width, height }) => [left, top, width, height];
  function hold(how, { pointerId, clientX, clientY }, box, scale, frame) {
    ask("hold", pointerId, { how, scale, at: [clientX, clientY], part: area(box), frame: frame && area(frame) });
  }
  const pull = ({ pointerId, clientX, clientY, shiftKey }) => ask("pull", pointerId, [clientX, clientY], shiftKey) ?? {};
  const drop = ({ pointerId, clientX, clientY, shiftKey }, on) => ask("drop", pointerId, [clientX, clientY], on, !!shiftKey) ?? {};

  function drag({ pointerId, target }, move, over) {
    try { target.setPointerCapture(pointerId); } catch {}
    const moved = event => { if (event.pointerId === pointerId) move?.(event); };
    const up = event => {
      if (event.pointerId !== pointerId) return;
      for (const [name, tell] of [["pointermove", moved], ["pointerup", up], ["pointercancel", up]]) removeEventListener(name, tell);
      root.classList.remove("held");
      over(event);
    };
    for (const [name, tell] of [["pointermove", moved], ["pointerup", up], ["pointercancel", up]]) addEventListener(name, tell);
    root.classList.add("held");
  }

  function beside({ clientX, clientY, target }) {
    if (target.closest(".jack, textarea, input, button")) return null;
    const near = [...root.querySelectorAll(".part[data-live]")].map(part => {
      const box = part.getBoundingClientRect();
      return [part, Math.hypot(beyond(clientX, box.left, box.right), beyond(clientY, box.top, box.bottom))];
    }).sort((a, b) => a[1] - b[1])[0];
    return near?.[1] <= 13 ? near[0] : null;
  }

  function control({ target, clientX, clientY }, right) {
    const first = target.closest(".part[data-live]");
    if (!first || !root.contains(first)) return;
    const accepts = ({ $part: part }) => right ? part.rightPress : part.locked || part.press || part.drag || part.edit;
    if (accepts(first)) return first;
    const slot = first.closest(".slot");
    for (const layer of document.elementsFromPoint(clientX, clientY)) {
      if (!slot?.contains(layer)) break;
      if (layer.matches(".part[data-live]") && accepts(layer)) return layer;
    }
  }

  function press(event) {
    if (event.button !== 0 && event.button !== 2 || !event.isPrimary || bench.far || event.target.closest("textarea, input")) return;
    const dom = control(event, event.button === 2) ?? (event.button === 0 && event.pointerType === "touch" ? beside(event) : null);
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
      const { drag: held, edit: field } = dom.$part, press = event.button === 2 ? dom.$part.rightPress : dom.$part.press, box = dom.getBoundingClientRect(), { values } = dom.$held;
      if (press && how !== "pull") {
        const { type, name, data = null, binding, value } = press;
        if (type === "action" || type === "hand") {
          hold(type, event, box, scale);
          act(id, name, { ...pull(event).event, gesture: "press", data });
          return drop(event);
        }
        if (type === "set") return set(id, binding, value);
        if (type === "flip") return set(id, binding, !values[binding]);
        if (type === "hold") {
          set(id, binding, true);
          if (tap) return setTimeout(() => set(id, binding, false), 160);
          return drag(event, null, () => set(id, binding, false));
        }
        if (type === "window") return bench.monitor(id, press);
        if (type === "remove") return bench.removed(id, press.input);
        if (elsewhere.has(type)) return bench.say(dom, "This opens only in Gemma.");
      }
      if (dom.$part.locked) return;
      if (held) {
        const { type, name, data = null, binding, follows } = held;
        if (tap && type === "scrub") return bench.say(dom, "Pull it to the side.");
        hold(type, event, box, scale, type === "action" && !follows ? dom.closest(".slot").getBoundingClientRect() : null);
        const move = event => {
          const { event: told, on } = pull(event);
          if (type === "action" || type === "hand") act(id, name, { ...told, gesture: "drag", data });
          else if (told) edit(id, held, told);
          else if (on != null) set(id, binding, on);
        };
        const over = event => {
          const { on, event: last } = drop(event, type === "flick" ? values[binding] : null);
          if (last) act(id, name, { ...last, gesture: "drag", data });
          if (on != null) set(id, binding, on);
        };
        move(event);
        return tap ? over(event) : drag(event, move, over);
      }
      if (field) {
        if (tap || !field.rules && how === "down") return typing(dom, id, field);
        if (!field.rules) return;
        hold("draw", event, box, scale);
        const { from, ...anew } = field.rules;
        return drag(event, event => {
          const { event: told, anew: late } = pull(event);
          if (told) edit(id, late ? { ...field, rules: anew } : field, told);
        }, event => { if (drop(event).clicks) typing(dom, id, field); });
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

  root.addEventListener("contextmenu", event => { if (!bench.far && control(event, true)) event.preventDefault(); });
  root.addEventListener("click", page);
  ready().then(() => root.addEventListener("pointerdown", press), () => {});
}
