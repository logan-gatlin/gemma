import type { Bench } from "./bench.js";
import type { Gesture } from "./engine/api.js";
import type { Action, Control, Part } from "./engine/view.js";
import { ask, ready } from "./gemma.js";

type Pointer = Pick<PointerEvent, "pointerId" | "target" | "clientX" | "clientY" | "shiftKey"> & { button?: number };
type Reached = readonly (readonly [Control, Part])[];
interface Job { key: string; moves?: boolean; run(): Promise<unknown> }
const pointerEvents = ["pointermove", "pointerup", "pointercancel"] as const;
const beyond = (at: number, low: number, high: number) => Math.max(0, low - at, at - high);
const EDIT = "$gemma.edit";
export function hands(bench: Bench, root: HTMLElement) {
  const elsewhere = new Set(["file", "folder", "target", "learn", "device", "channel", "open"]);
  let busy = false, waiting: Job[] = [];

  async function send(job: Job) {
    const last = waiting.at(-1);
    if (last && job.moves && last.moves && last.key === job.key) waiting[waiting.length - 1] = job;
    else waiting.push(job);
    if (busy) return;
    busy = true;
    try {
      while (waiting.length) await waiting.shift()!.run();
    } catch (error) {
      bench.failed(error);
    }
    busy = false;
  }
  const act = (id: string, name: string, event: NonNullable<Gesture>) => send({ key: id + name + event.binding + event.path, moves: !event.begin, run: () => bench.act(id, name, event) });
  const set = (id: string, key: string, value: unknown) => send({ key: id + key, run: () => bench.set(id, { [key]: value }) });
  function grip(names: readonly (string | undefined)[]) {
    const held = names.filter(name => name !== undefined);
    bench.grips.push(...held);
    return () => send({ key: "", run: async () => { for (const name of held) bench.grips.splice(bench.grips.indexOf(name), 1); } });
  }
  const edit = (id: string, field: Action, event: NonNullable<Gesture>) => act(id, field.action ?? EDIT, { ...event, binding: field.binding, path: field.path ?? "", rules: field.rules });

  const area = ({ left, top, width, height }: DOMRect) => [left, top, width, height];
  function hold(how: string, { pointerId, clientX, clientY }: Pointer, box: DOMRect, scale: number, frame?: DOMRect | null) {
    ask("hold", pointerId, { how, scale, at: [clientX, clientY], part: area(box), frame: frame && area(frame) });
  }
  const pull = ({ pointerId, clientX, clientY, shiftKey }: Pointer) => ask("pull", pointerId, [clientX, clientY], shiftKey) ?? {};
  const drop = ({ pointerId, clientX, clientY, shiftKey }: Pointer) => ask("drop", pointerId, [clientX, clientY], !!shiftKey) ?? {};

  function drag({ pointerId, target }: Pointer, move: (event: PointerEvent) => void, over: (event: PointerEvent) => void) {
    try { if (target instanceof Element) target.setPointerCapture(pointerId); } catch {}
    const moved = (event: PointerEvent) => { if (event.pointerId === pointerId) move(event); };
    const up = (event: PointerEvent) => {
      if (event.pointerId !== pointerId) return;
      for (const name of pointerEvents) window.removeEventListener(name, name === "pointermove" ? moved : up);
      root.classList.remove("held");
      over(event);
    };
    for (const name of pointerEvents) window.addEventListener(name, name === "pointermove" ? moved : up);
    root.classList.add("held");
  }

  function beside({ clientX, clientY, target }: PointerEvent) {
    if (!(target instanceof Element)) return null;
    if (target.closest(".jack, textarea, input, button")) return null;
    const near = [...root.querySelectorAll<Control>(".part[data-live]")].map(part => {
      const box = part.getBoundingClientRect();
      return [part, Math.hypot(beyond(clientX, box.left, box.right), beyond(clientY, box.top, box.bottom))] as const;
    }).sort((a, b) => a[1] - b[1])[0];
    return near?.[1] <= 13 ? near[0] : null;
  }

  function control({ target, clientX, clientY }: MouseEvent, right: boolean) {
    if (!(target instanceof Element)) return;
    const first = target.closest<Control>(".part[data-live]");
    if (!first || !root.contains(first)) return;
    const accepts = ({ $part: part }: Control) => right ? part.rightPress : part.locked || part.press || part.drag || part.edit;
    if (accepts(first)) return first;
    const slot = first.closest(".slot");
    for (const layer of document.elementsFromPoint(clientX, clientY)) {
      if (!slot?.contains(layer)) break;
      const part = layer.closest<Control>(".part[data-live]");
      if (part === layer && accepts(part)) return part;
    }
  }

  function reach(first: Control): Reached {
    const found: [Control, Part][] = [];
    for (let dom: Control | null = first; dom && root.contains(dom); dom = dom.parentElement!.closest<Control>(".part[data-live]")) found.push([dom, dom.$part]);
    return found;
  }

  function press(event: PointerEvent) {
    if (!(event.target instanceof Element)) return;
    if (event.button !== 0 && event.button !== 2 || !event.isPrimary || bench.far || event.target.closest("textarea, input")) return;
    const dom = control(event, event.button === 2) ?? (event.button === 0 && event.pointerType === "touch" ? beside(event) : null);
    if (!dom || !root.contains(dom)) return;
    event.preventDefault();
    document.activeElement?.closest<HTMLElement>(".entry")?.blur();
    const parts = reach(dom), free = grip(parts.flatMap(([, { press, rightPress, drag, edit }]) => [press?.name, rightPress?.name, drag?.name, edit?.action]));
    const start = (event: Pointer, how: "tap" | "down" | "pull") => { if (!engage(parts, event, how, free)) free(); };
    if (event.pointerType !== "touch" || dom.dataset.free !== undefined) return start(event, "down");
    const { pointerId, clientX, clientY } = event, seen = (event: PointerEvent) => {
      if (event.pointerId !== pointerId) return;
      const [x, y] = [Math.abs(event.clientX - clientX), Math.abs(event.clientY - clientY)], over = event.type !== "pointermove", tapped = event.type === "pointerup" && Math.max(x, y) < 10;
      if (!over && (x < 6 || x < y)) return;
      for (const name of pointerEvents) window.removeEventListener(name, seen);
      if (!over || tapped) start({ pointerId, clientX, clientY, target, shiftKey: false }, over ? "tap" : "pull");
      else free();
    }, { target } = event;
    for (const name of pointerEvents) window.addEventListener(name, seen);
  }

  function engage(parts: Reached, event: Pointer, how: "tap" | "down" | "pull", free: () => void): boolean | void {
    const [[first]] = parts, { id } = first.$held, tap = how === "tap";
    let scale = bench.scale;
    for (let mount = first.closest<HTMLElement>(".mounted"); mount; mount = mount.parentElement?.closest<HTMLElement>(".mounted") ?? null) scale *= Number(mount.dataset.scale);
    bench.touched(first);
    for (const [dom, part] of parts) {
      const { drag: held, edit: field } = part, press = event.button === 2 ? part.rightPress : part.press, box = dom.getBoundingClientRect();
      if (press && how !== "pull") {
        const { type, name, data = null, binding, value } = press;
        if (type === "action" || type === "hand") {
          hold(type, event, box, scale);
          act(id, name!, { ...pull(event).event, gesture: "press", data });
          return void drop(event);
        }
        if (type === "set") return void set(id, binding!, value);
        if (type === "window") return void bench.monitor(id, press);
        if (type && elsewhere.has(type)) return bench.say(dom, "This opens only in Gemma.");
      }
      if (part.locked) return;
      if (held) {
        const { type, name, data = null, follows } = held;
        if (tap && type === "scrub") return bench.say(dom, "Pull it to the side.");
        hold(type!, event, box, scale, type === "action" && !follows ? dom.closest(".slot")!.getBoundingClientRect() : null);
        const move = (event: Pointer) => {
          const { event: told } = pull(event);
          if (type === "action" || type === "hand") act(id, name!, { ...told, gesture: "drag", data });
          else if (told) edit(id, held, told);
        };
        const over = (event: Pointer) => {
          const { event: last } = drop(event);
          if (last) act(id, name!, { ...last, gesture: "drag", data });
          free();
        };
        move(event);
        if (tap) over(event); else drag(event, move, over);
        return true;
      }
      if (field) {
        if (tap || !field.rules && how === "down") return typing(dom, id, field);
        if (!field.rules) return;
        hold("draw", event, box, scale);
        const { from, ...anew } = field.rules;
        drag(event, event => {
          const { event: told, anew: late } = pull(event);
          if (told) edit(id, late ? { ...field, rules: anew } : field, told);
        }, event => {
          if (drop(event).clicks) typing(dom, id, field);
          free();
        });
        return true;
      }
    }
  }

  function typing(dom: Control, id: string, field: Action) {
    const box = dom.getBoundingClientRect(), whole = root.getBoundingClientRect(), look = getComputedStyle(dom), { scale } = bench, entry = document.createElement("input");
    Object.assign(entry, { className: "entry", value: field.text ?? "", spellcheck: false, type: "text", inputMode: field.rules ? "text" : "" });
    entry.setAttribute("aria-label", field.binding!);
    const free = grip([field.action]);
    entry.style.cssText = `left:${(box.left - whole.left) / scale}px;top:${(box.top - whole.top) / scale}px;width:${box.width / scale}px;height:${box.height / scale}px;font-size:${parseFloat(look.fontSize)}px;text-align:${field.rules ? "right" : "left"};padding:0 ${field.rules ? 10 : 9}px`;
    root.append(entry);
    entry.focus();
    entry.select();
    let over = false;
    const done = (keep: boolean) => {
      if (over) return;
      over = true;
      const { value } = entry;
      entry.remove();
      if (keep && value !== (field.text ?? "")) edit(id, field, { gesture: "type", begin: true, text: value });
      free();
    };
    entry.addEventListener("blur", () => done(true));
    entry.addEventListener("keydown", event => {
      event.stopPropagation();
      if (event.key === "Enter") done(true);
      if (event.key === "Escape") done(false);
    });
  }

  function page(event: MouseEvent) {
    if (!(event.target instanceof Element)) return;
    const dom = event.target.closest<HTMLElement>("[data-field]");
    if (!dom || bench.far || !root.contains(dom) || dom.querySelector("textarea")) return;
    const { $held: held } = dom.closest<Control>("[data-node]")!, { id } = held, key = dom.dataset.field!, paper = dom.querySelector(".sheet:not(.under)");
    if (held.locked({ edit: { binding: key } })) return;
    const pad = document.createElement("textarea");
    Object.assign(pad, { className: "entry pad", value: held.values[key] ?? "", spellcheck: false });
    pad.setAttribute("aria-label", key);
    paper!.append(pad);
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
